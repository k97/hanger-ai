//! Replace a config file's text safely, keep a copy of what was there, and
//! put it back on request.
//!
//! `ops` calls `safe_replace`; `set_member` is for key-level writes, which the
//! per-project switch will call (not wired yet). `edit` produces the text; this module is the one
//! place that puts text on disk. It never logs, and it takes the backups
//! folder as a parameter: the caller passes a folder under the app's data
//! directory, so nothing here depends on the working directory. A path that
//! is not absolute is refused, for the file and for the backups folder alike.
//!
//! # A write
//!
//! `safe_replace`, ported from mcpick's `safe_content_write`
//! (`src/utils/safe-apply.ts`; Copyright (c) 2026 Scott Spence, MIT licence),
//! with the differences marked †:
//!
//! 1. † The new text must parse as its format before the disk is touched.
//! 2. † The path is resolved with `fs::canonicalize`, and the real file is the
//!    one written. A config that is a link into a dotfiles repo stays a link.
//! 3. † The file is read again and compared with what the caller read. If the
//!    bytes differ, or the file is there when the caller found none, or gone
//!    when the caller found one, the answer is `ChangedSinceRead` and nothing
//!    is written.
//! 4. The current bytes are copied into the backups folder, and a receipt is
//!    written beside the copy. The folder is made 0700 if it is missing; the
//!    files in it are 0600.
//! 5. The new text goes to a temp file in the real file's own folder, † made
//!    with the original's permission bits before any text is in it, then
//!    `sync_all`, then `rename` over the real file.
//! 6. The file is read back. If it does not hold the new text, or the text
//!    does not parse, the original bytes are put back (a file this write
//!    created is removed), the backup and receipt are deleted, and the answer
//!    is `Verify`.
//! 7. † The newest 20 backups of that file are kept, and so is anything
//!    younger than 30 days; what is past both is deleted together with its
//!    receipt. Age is read from the real clock.
//!
//! mcpick's dry-run session is not ported: `edit` is pure, so the text a
//! write would put down can be had without calling this module. mcpick makes
//! the file's folder when it is missing; this does not, and refuses.
//!
//! # Names in the backups folder
//!
//! - A backup: `config-<basename>-<stamp>-<hash>.<ext>`. `<stamp>` is
//!   milliseconds since the Unix epoch, zero-padded to 14 digits. `<hash>` is
//!   the first 10 hex digits of the SHA-256 of the real path. `<ext>` is the
//!   original's extension, `json` where it has none. Two writes of one file
//!   in one millisecond do not share a name: the second takes the next
//!   millisecond, and its receipt's `at_ms` says the same.
//! - Its receipt: `<backup name>.receipt.json`.
//! - The receipt of a write that created the file, which has no backup:
//!   `created-<basename>-<stamp>-<hash>.receipt.json`.
//!
//! A receipt file is listed only when its name is the one its own `path` and
//! `at_ms` give, and its `backup_file` is the file it sits beside. So a
//! receipt cannot send an Undo to a backup somewhere else.
//!
//! # Undo
//!
//! `latest_receipts` and `undo` stand where mcpick has `list_config_backups`
//! and `restore_config_backup`. mcpick restores a backup over whatever the
//! file holds by then, and re-serialises a JSON one; neither is done here.
//!
//! `undo` puts back what a receipt's write replaced, and only while the file
//! still holds exactly what that write left: the file's SHA-256 must equal
//! the receipt's `after_sha256`. The backup must still be there and must
//! still hash to `before_sha256`. The restore is a `safe_replace` of its own,
//! so it is backed up and receipted and can itself be undone. It is checked
//! as TOML where the backup's name ends in `.toml`, and otherwise in the
//! copy's own format (strict JSON where it parses as strict, else JSONC).
//!
//! Undo of a write that created the file removes the file, under the same
//! hash check. The removal keeps a copy and a receipt too, so undoing it
//! brings the file back.
//!
//! # Restore
//!
//! `restore_backup` puts back the copy any receipt kept, whatever the file
//! holds by then, as a write of its own (`what` = "restore · <what>") that
//! `undo` takes back. It refuses a key receipt (those are undone by key), a
//! write that kept no copy, a copy that is gone or altered, and a file that
//! already holds the copy. `history` reports what `undo` and `restore_backup`
//! would do for each receipt, by running the same checks, writing nothing.
//!
//! # Key-level writes
//!
//! `set_member` puts one string in, or takes it out of, a JSON list at a path
//! of object keys (Claude Code's `projects.<dir>.disabledMcpServers` in
//! `~/.claude.json`). It reads the file fresh, edits the text through the CST
//! (never re-serialised, so the engine's other keys, comments and order stay),
//! and writes through `safe_replace`'s own path. The receipt file carries one
//! more field, `key`; `latest_receipts` still lists it as a plain `Receipt`.
//!
//! `undo` hands a receipt that carries `key` to `undo_key` before it looks at
//! the file's hash: the engine rewrites `~/.claude.json` all the time, so the
//! whole-file check would refuse nearly every Undo. `undo_key` asks only
//! whether the list still holds what the write left, and writes the opposite.
//! A project with no entry in the file is refused on an add, not created.
//!
//! # Command receipts
//!
//! A write made through a vendor's own CLI (Q6) is recorded as a
//! `CommandReceipt`: what was done, and the argv that takes it back. It holds
//! ids and argv only, never a config value. Where the reverse needs the entry
//! that was removed (Claude Code's `add-json`), the receipt names a stash
//! record; the entry stays in the stash and is never in a receipt. This module
//! runs no command. Receipts live as `<uuid>.json` in `<data>/commands`, and a
//! file counts only when its name and its own `id` agree.
//!
//! # Known limits
//!
//! - Two Hanger writes to one file at the same moment are not serialised.
//!   There is no lock.
//! - Between the comparison in step 3 and the rename in step 5 there is a
//!   window, as long as it takes to write the backup, the receipt and the
//!   temp file. A save another program makes inside it is replaced by the
//!   rename and is in no backup: the backup holds the bytes from before it.
//! - The rename gives the file a new inode. Its permission bits are carried
//!   over; its owner, extended attributes, ACL and any hard links are not.
//! - The folder is not synced after the rename, so a power cut straight after
//!   a write can bring back the old file.
//! - Undo picks TOML from the backup's extension. A TOML file whose
//!   name does not end in `.toml` can be written and cannot be undone: the
//!   restore is refused with `Verify`, and nothing is written.
//! - A file whose text is not UTF-8 cannot be written at all: the caller's
//!   copy of it is a `&str`.

use std::fs::{self, DirBuilder, File, OpenOptions, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use jsonc_parser::cst::{CstInputValue, CstNode, CstObject, CstObjectProp, CstRootNode};

use crate::mcp::dialect::strip_jsonc;
use super::edit::JSONC;

/// Why a write or an Undo did not happen.
///
/// No variant carries text from a file. Each string is one of this module's
/// own sentences, followed at most by the name of an `io::ErrorKind`. It is
/// never a parser's message: toml's quotes the line it failed on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyError {
    /// The file is not as the caller read it. Nothing was written.
    ChangedSinceRead,
    /// The copy of the current file, or its receipt, could not be kept.
    /// Nothing was written.
    Backup(String),
    /// The new text could not be put in place. The file is as it was.
    Write(String),
    /// The new text does not parse, or did not read back after the write.
    Verify(String),
    /// The receipt's write cannot be taken back.
    NotUndoable(String),
}

/// What a file's text has to parse as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// JSON with comments and trailing commas: what `dialect::strip_jsonc`
    /// lets through to serde_json.
    Jsonc,
    /// JSON as `JSON.parse` reads it. Gemini CLI's state file.
    StrictJson,
    Toml,
}

/// The record of one write. Ids, hashes, names and a path: never file content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    /// A uuid.
    pub id: String,
    /// The real file, with links resolved.
    pub path: String,
    /// A file name inside the backups folder, never a full path. `None` for a
    /// write that created the file: there was nothing to copy.
    pub backup_file: Option<String>,
    /// Empty where there was no file before the write.
    pub before_sha256: String,
    /// Empty where there is no file after it: an Undo that removed one.
    pub after_sha256: String,
    pub at_ms: i64,
    /// Supplied by the caller: ids such as `codex · beta · off`.
    pub what: String,
}

/// Which program runs a receipt's reverse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReverseProgram {
    Gh,
    Claude,
    SkillSwitch,
    /// Hanger's own install of a skill (`skill_source::install`): the reverse names its install record.
    SkillInstall,
}

/// A write made through a vendor's own CLI (Q6): what was done, and the
/// command that takes it back. Ids and argv only, never a config value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandReceipt {
    /// "cmd:<uuid>".
    pub id: String,
    pub at_ms: i64,
    /// "<engine_id or tool> · <verb> · <name>", ids only, e.g.
    /// "claude-code · remove · github", "gh skill · install · pdf".
    pub what: String,
    pub program: ReverseProgram,
    /// argv after the program. Empty: this write has no Undo.
    pub reverse_args: Vec<String>,
    /// A stash record whose kept entry goes on the reverse's stdin (a Claude
    /// Code remove's `add-json`). The entry itself stays in the stash, one of
    /// the anti-goal's two named places, and is never in a receipt.
    pub reverse_stdin_stash: Option<String>,
}

/// One string in a JSON list, at a path of object keys from the root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyEdit {
    /// e.g. ["projects", "/Users/k/Work/app", "disabledMcpServers"]. The last
    /// key names the list; every key before it names an object.
    pub key_path: Vec<String>,
    /// The string the write puts in or takes out.
    pub member: String,
    /// true: the write leaves `member` in the list. false: it leaves it out.
    pub present: bool,
}

/// A receipt for a key-level write: `Receipt`, unchanged, plus the key. On
/// disk it is the same `<backup>.receipt.json` with one more field, `key`,
/// so `latest_receipts` lists it as a plain `Receipt`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyReceipt {
    #[serde(flatten)]
    pub receipt: Receipt,
    pub key: KeyEdit,
}

/// A receipt file as stored: `key` is there only for a key-level write.
#[derive(Deserialize)]
struct Stored {
    #[serde(flatten)]
    receipt: Receipt,
    #[serde(default)]
    key: Option<KeyEdit>,
}

/// The two things a test replaces: the clock, and the check made after the
/// rename. `safe_replace` passes the real ones.
#[doc(hidden)]
pub struct Seams<'a> {
    pub at_ms: i64,
    /// Given the text read back from disk; `false` puts the original back.
    pub verify: &'a dyn Fn(&str) -> bool,
}

/// How many backups of one file are kept (ruling 21 in the plan). Q9, round
/// 43: past this count a copy still stays until `KEPT_AT_LEAST_MS` old.
const KEPT_PER_FILE: usize = 20;
/// No backup or receipt is deleted before it is this old: 30 days.
const KEPT_AT_LEAST_MS: i64 = 30 * 24 * 60 * 60 * 1000;
const RECEIPT_SUFFIX: &str = ".receipt.json";
/// The mode of a file this module creates where there was none.
const PRIVATE_FILE: u32 = 0o600;
const PRIVATE_FOLDER: u32 = 0o700;
/// How many later milliseconds are tried for a free backup name.
const STAMPS_TRIED: i64 = 1_000;

const PATH_NOT_ABSOLUTE: &str = "the file's path is not absolute";
const PATH_NOT_UTF8: &str = "the file's path is not valid UTF-8";
const PATH_UNRESOLVED: &str = "the file's real location could not be resolved";
const NO_FOLDER: &str = "the folder the file belongs in could not be resolved";
const UNREADABLE: &str = "the file could not be read";
const BACKUPS_NOT_ABSOLUTE: &str = "the backups folder's path is not absolute";
const NO_BACKUPS_FOLDER: &str = "the backups folder could not be made";
const NO_BACKUP: &str = "the copy of the current file could not be written";
const NO_RECEIPT: &str = "the receipt could not be written";
const NO_FREE_NAME: &str = "no free name was found for the backup";
const NOT_WRITTEN: &str = "the new text could not be put in place";
const NOT_REMOVED: &str = "the file could not be removed";
const DOES_NOT_PARSE: &str = "the new text does not parse as the file's format";
const NOT_READ_BACK: &str =
    "the file did not read back as written, and the original was put back";
const NOT_PUT_BACK: &str =
    "the file did not read back as written, and the original could not be put back; a copy of it is in the backups folder";
const NO_PARENT: &str = "the object the list belongs in is not in the file";
const NOT_A_LIST: &str = "the key does not hold a list of names";
const NO_COMMAND_RECEIPT: &str = "the command receipt could not be written";
const NO_SUCH_RECEIPT: &str = "no receipt has that id";
const MOVED_ON: &str = "the file no longer holds what that write left";
const BACKUP_GONE: &str = "the backup for that write is no longer there";
const BACKUP_ALTERED: &str = "the backup for that write is no longer what was backed up";
const BY_KEY_ONLY: &str = "a file written by key is undone by key, not restored from a copy";
const NO_COPY: &str = "that write kept no copy";
const SAME_AS_NOW: &str = "the file already holds that copy";

/// Replace `path`'s text with `next`, keeping a copy of what was there.
///
/// `expected_before` is what the caller read: `Some(text)` when the file must
/// still hold exactly those bytes, `None` when it must not exist yet (Gemini
/// CLI's state file on first use). Anything else is `ChangedSinceRead`.
///
/// `backups` is the folder for the copy and its receipt. `what` goes into the
/// receipt as given, so it holds ids and never file content.
pub fn safe_replace(
    path: &Path,
    expected_before: Option<&str>,
    next: &str,
    format: Format,
    backups: &Path,
    what: &str,
) -> Result<Receipt, ApplyError> {
    let seams = Seams { at_ms: now_ms(), verify: &|text| parses(text, format) };
    safe_replace_with(path, expected_before, next, format, backups, what, seams)
}

/// `safe_replace`, with the clock and the after-write check supplied.
#[doc(hidden)]
pub fn safe_replace_with(
    path: &Path,
    expected_before: Option<&str>,
    next: &str,
    format: Format,
    backups: &Path,
    what: &str,
    seams: Seams<'_>,
) -> Result<Receipt, ApplyError> {
    replace(path, expected_before, next, format, backups, what, seams, None)
}

/// `safe_replace_with`, and the key a key-level write records in its receipt.
#[allow(clippy::too_many_arguments)]
fn replace(
    path: &Path,
    expected_before: Option<&str>,
    next: &str,
    format: Format,
    backups: &Path,
    what: &str,
    seams: Seams<'_>,
    key: Option<&KeyEdit>,
) -> Result<Receipt, ApplyError> {
    if !parses(next, format) {
        return Err(ApplyError::Verify(DOES_NOT_PARSE.to_string()));
    }
    if !path.is_absolute() {
        return Err(ApplyError::Write(PATH_NOT_ABSOLUTE.to_string()));
    }
    if !backups.is_absolute() {
        return Err(ApplyError::Backup(BACKUPS_NOT_ABSOLUTE.to_string()));
    }

    // Whether anything is at the path, a link whose target is missing included.
    let is_there = match fs::symlink_metadata(path) {
        Ok(_) => true,
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(ApplyError::Write(note(PATH_UNRESOLVED, &error))),
    };
    let (real, original) = match (is_there, expected_before) {
        (false, Some(_)) => return Err(ApplyError::ChangedSinceRead),
        (true, expected) => {
            let real = fs::canonicalize(path)
                .map_err(|error| ApplyError::Write(note(PATH_UNRESOLVED, &error)))?;
            let Some(expected) = expected else { return Err(ApplyError::ChangedSinceRead) };
            let original = read_for_replacing(&real, expected.as_bytes())?;
            (real, Some(original))
        }
        (false, None) => {
            let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
                return Err(ApplyError::Write(NO_FOLDER.to_string()));
            };
            let folder = fs::canonicalize(folder)
                .map_err(|error| ApplyError::Write(note(NO_FOLDER, &error)))?;
            (folder.join(name), None)
        }
    };
    let real_text = real.to_str().ok_or_else(|| ApplyError::Write(PATH_NOT_UTF8.to_string()))?;

    let before = original.as_ref().map(|original| original.bytes.as_slice());
    let kept = keep(backups, real_text, before, sha256_hex(next.as_bytes()), seams.at_ms, what, key)?;

    let mode = original.as_ref().map_or(PRIVATE_FILE, |original| original.mode);
    if let Err(error) = write_atomic(&real, next.as_bytes(), mode) {
        // The rename did not happen, so the file is as it was.
        kept.discard();
        return Err(ApplyError::Write(note(NOT_WRITTEN, &error)));
    }

    let read_back = fs::read(&real).ok().filter(|bytes| bytes == next.as_bytes());
    let landed = read_back
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .is_some_and(|text| (seams.verify)(&text));
    if !landed {
        let put_back = match &original {
            Some(original) => write_atomic(&real, &original.bytes, original.mode),
            None => remove_if_there(&real),
        };
        return Err(match put_back {
            Ok(()) => {
                kept.discard();
                ApplyError::Verify(NOT_READ_BACK.to_string())
            }
            // The backup and its receipt stay: they are the way back.
            Err(error) => ApplyError::Verify(note(NOT_PUT_BACK, &error)),
        });
    }

    evict(backups, real_text);
    Ok(kept.receipt)
}

/// Take back the write a receipt records.
///
/// Refused with `NotUndoable` unless the file still holds exactly what that
/// write left, and the backup is still there and still what was backed up.
/// The returned receipt is the Undo's own, and can be undone in turn.
pub fn undo(receipt_id: &str, backups: &Path) -> Result<Receipt, ApplyError> {
    let (receipt, key) = stored(backups, receipt_id)
        .ok_or_else(|| ApplyError::NotUndoable(NO_SUCH_RECEIPT.to_string()))?;
    if let Some(key) = key {
        // Before the whole-file hash: the engine rewrites its own file.
        return undo_key_for(&receipt, key, backups, &|| {}).map(|undone| undone.receipt);
    }
    let path = Path::new(&receipt.path);
    let what = format!("undo · {}", receipt.what);
    match undo_step(&receipt, backups)? {
        // The write created the file, so taking it back removes the file.
        UndoStep::Remove(written) => remove_keeping_a_copy(path, &written, backups, &what),
        // `current` is what was hashed, so a save that lands between that
        // check and this write is caught by the comparison `safe_replace` makes.
        UndoStep::Put { current, copy, format } => {
            safe_replace(path, current.as_deref(), &copy, format, backups, &what)
        }
    }
}

/// What a whole-file `undo` would do, once its checks pass.
enum UndoStep {
    Remove(Vec<u8>),
    Put { current: Option<String>, copy: String, format: Format },
}

/// The checks `undo` makes before it writes, for a receipt with no key.
fn undo_step(receipt: &Receipt, backups: &Path) -> Result<UndoStep, ApplyError> {
    let moved_on = || ApplyError::NotUndoable(MOVED_ON.to_string());
    let current = read_current(Path::new(&receipt.path))?;
    // An absent file hashes to the empty string, as it does in a receipt.
    let current_sha256 = current.as_deref().map(sha256_hex).unwrap_or_default();
    if current_sha256 != receipt.after_sha256 {
        return Err(moved_on());
    }
    let Some(backup_name) = &receipt.backup_file else {
        return current.map(UndoStep::Remove).ok_or_else(moved_on);
    };
    let copy = read_copy(receipt, backup_name, backups)?;
    let current = current.map(String::from_utf8).transpose().map_err(|_| moved_on())?;
    let format = whole_file_format(backup_name, &copy);
    Ok(UndoStep::Put { current, copy, format })
}

/// The file's bytes, `None` where it is not there.
fn read_current(path: &Path) -> Result<Option<Vec<u8>>, ApplyError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(ApplyError::NotUndoable(note(UNREADABLE, &error))),
    }
}

/// A receipt's kept copy, which must still be there and still be what was kept.
fn read_copy(receipt: &Receipt, backup_name: &str, backups: &Path) -> Result<String, ApplyError> {
    let copy = fs::read(backups.join(backup_name))
        .map_err(|error| ApplyError::NotUndoable(note(BACKUP_GONE, &error)))?;
    if sha256_hex(&copy) != receipt.before_sha256 {
        return Err(ApplyError::NotUndoable(BACKUP_ALTERED.to_string()));
    }
    String::from_utf8(copy).map_err(|_| ApplyError::NotUndoable(BACKUP_ALTERED.to_string()))
}

/// The format a whole-file write-back is checked as, for `undo` and
/// `restore_backup` alike: TOML by the copy's name, else the copy's own. The
/// copy is this file at an earlier moment, text the engine already accepted,
/// so the file's current format adds no safety and would refuse a legitimate
/// Undo of the write that removed its only comment.
fn whole_file_format(backup_name: &str, copy: &str) -> Format {
    if backup_name.ends_with(".toml") { Format::Toml } else { format_of(copy) }
}

/// Put back the copy a receipt kept: the file as it was before that write.
/// Itself a write, with a receipt (`what` = "restore · <what>"), so `undo`
/// takes it back. A file that is gone since is made again.
pub fn restore_backup(receipt_id: &str, backups: &Path) -> Result<Receipt, ApplyError> {
    let (receipt, key) = stored(backups, receipt_id)
        .ok_or_else(|| ApplyError::NotUndoable(NO_SUCH_RECEIPT.to_string()))?;
    let (current, copy, format) = restore_step(&receipt, key.is_some(), backups)?;
    let what = format!("restore · {}", receipt.what);
    safe_replace(Path::new(&receipt.path), current.as_deref(), &copy, format, backups, &what)
}

/// The checks `restore_backup` makes before it writes: the file's current
/// text, the copy, and the format the copy is checked as.
fn restore_step(
    receipt: &Receipt,
    has_key: bool,
    backups: &Path,
) -> Result<(Option<String>, String, Format), ApplyError> {
    let refuse = |sentence: &str| ApplyError::NotUndoable(sentence.to_string());
    if has_key {
        return Err(refuse(BY_KEY_ONLY));
    }
    let backup_name = receipt.backup_file.as_deref().ok_or_else(|| refuse(NO_COPY))?;
    let copy = read_copy(receipt, backup_name, backups)?;
    let current = read_current(Path::new(&receipt.path))?;
    if current.as_deref() == Some(copy.as_bytes()) {
        return Err(refuse(SAME_AS_NOW));
    }
    let current = current.map(String::from_utf8).transpose().map_err(|_| refuse(UNREADABLE))?;
    let format = whole_file_format(backup_name, &copy);
    Ok((current, copy, format))
}

/// One receipt, and what it can still do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub receipt: Receipt,
    pub key: Option<KeyEdit>,
    /// `undo` would not refuse with `NotUndoable` before writing.
    pub undoable: bool,
    /// `restore_backup` would not refuse with `NotUndoable` before writing.
    pub restorable: bool,
}

/// Every receipt, newest first, with what each can still do.
pub fn history(backups: &Path) -> Vec<HistoryEntry> {
    listed_with_keys(backups)
        .into_iter()
        .map(|(receipt, key, _)| {
            let undoable = match &key {
                Some(key) => key_still_left(&receipt, key).is_ok(),
                None => undo_step(&receipt, backups).is_ok(),
            };
            let restorable = restore_step(&receipt, key.is_some(), backups).is_ok();
            HistoryEntry { receipt, key, undoable, restorable }
        })
        .collect()
}

/// Put `edit.member` in, or take it out of, the list at `edit.key_path` in
/// the file at `path`, read fresh. `Ok(None)`: already so, nothing written.
pub fn set_member(
    path: &Path,
    edit: &KeyEdit,
    backups: &Path,
    what: &str,
) -> Result<Option<KeyReceipt>, ApplyError> {
    set_member_with(path, edit, backups, what, &|| {})
}

/// `set_member`, with a hook run after the read and before the write.
#[doc(hidden)]
pub fn set_member_with(
    path: &Path,
    edit: &KeyEdit,
    backups: &Path,
    what: &str,
    before_write: &dyn Fn(),
) -> Result<Option<KeyReceipt>, ApplyError> {
    set_member_rewritten(path, edit, backups, what, before_write, &|text| text)
}

/// `set_member_with`'s body, with a hook that rewrites the edited text before
/// it is checked and written: a test's way to see which format is enforced.
#[doc(hidden)]
pub fn set_member_rewritten(
    path: &Path,
    edit: &KeyEdit,
    backups: &Path,
    what: &str,
    before_write: &dyn Fn(),
    rewrite: &dyn Fn(String) -> String,
) -> Result<Option<KeyReceipt>, ApplyError> {
    if !path.is_absolute() {
        return Err(ApplyError::Write(PATH_NOT_ABSOLUTE.to_string()));
    }
    let bytes = fs::read(path).map_err(|error| ApplyError::Write(note(UNREADABLE, &error)))?;
    let text = String::from_utf8(bytes).map_err(|_| ApplyError::Write(UNREADABLE.to_string()))?;
    let Some(next) = member_text(&text, &edit.key_path, &edit.member, edit.present)? else {
        return Ok(None);
    };
    let next = rewrite(next);
    before_write();
    let format = format_of(&text);
    let seams = Seams { at_ms: now_ms(), verify: &|text| parses(text, format) };
    let receipt = replace(path, Some(&text), &next, format, backups, what, seams, Some(edit))?;
    Ok(Some(KeyReceipt { receipt, key: edit.clone() }))
}

/// The format a key-level write checks its text and its read-back as: Claude
/// Code reads `~/.claude.json` with strict `JSON.parse`, so a file that is
/// strict JSON stays checked as strict, and anything looser as JSONC.
#[doc(hidden)]
pub fn format_of(text: &str) -> Format {
    if parses(text, Format::StrictJson) { Format::StrictJson } else { Format::Jsonc }
}

/// Take back one key write: re-read the file, require the list to hold what
/// the write left (`key.present`), and write the opposite. The reply is the
/// Undo's own `KeyReceipt` (`what` = "undo · <what>"), undoable in turn.
pub fn undo_key(receipt_id: &str, backups: &Path) -> Result<KeyReceipt, ApplyError> {
    undo_key_with(receipt_id, backups, &|| {})
}

/// `undo_key`, with a hook run after the read and before the write.
#[doc(hidden)]
pub fn undo_key_with(
    receipt_id: &str,
    backups: &Path,
    before_write: &dyn Fn(),
) -> Result<KeyReceipt, ApplyError> {
    match stored(backups, receipt_id) {
        Some((receipt, Some(key))) => undo_key_for(&receipt, key, backups, before_write),
        _ => Err(ApplyError::NotUndoable(NO_SUCH_RECEIPT.to_string())),
    }
}

fn undo_key_for(
    receipt: &Receipt,
    key: KeyEdit,
    backups: &Path,
    before_write: &dyn Fn(),
) -> Result<KeyReceipt, ApplyError> {
    let not_undoable = |sentence: &str| ApplyError::NotUndoable(sentence.to_string());
    let path = Path::new(&receipt.path);
    key_still_left(receipt, &key)?;
    let opposite = KeyEdit { present: !key.present, ..key };
    let what = format!("undo · {}", receipt.what);
    set_member_with(path, &opposite, backups, &what, before_write)?
        .ok_or_else(|| not_undoable(MOVED_ON))
}

/// The check `undo_key` makes before it writes: the list still holds what the
/// write left, so the same edit changes nothing.
fn key_still_left(receipt: &Receipt, key: &KeyEdit) -> Result<(), ApplyError> {
    let current = fs::read_to_string(&receipt.path)
        .map_err(|error| ApplyError::NotUndoable(note(UNREADABLE, &error)))?;
    match member_text(&current, &key.key_path, &key.member, key.present) {
        Ok(None) => Ok(()),
        _ => Err(ApplyError::NotUndoable(MOVED_ON.to_string())),
    }
}

/// Pure: `text` with `member` in or out of the list at `key_path`.
/// `Ok(None)` when it already is.
pub fn member_text(
    text: &str,
    key_path: &[String],
    member: &str,
    present: bool,
) -> Result<Option<String>, ApplyError> {
    let not_a_list = || ApplyError::Write(NOT_A_LIST.to_string());
    let root = CstRootNode::parse(text, &JSONC)
        .map_err(|_| ApplyError::Verify(DOES_NOT_PARSE.to_string()))?;
    let Some((last, parents)) = key_path.split_last() else {
        return Err(ApplyError::Write(NO_PARENT.to_string()));
    };
    let mut parent = root.object_value();
    for key in parents {
        parent = parent.and_then(|o| last_prop(&o, key)).and_then(|p| p.object_value());
    }
    let Some(parent) = parent else {
        return if present { Err(ApplyError::Write(NO_PARENT.to_string())) } else { Ok(None) };
    };
    let Some(prop) = last_prop(&parent, last) else {
        if !present {
            return Ok(None);
        }
        parent.append(last, CstInputValue::Array(vec![CstInputValue::String(member.to_string())]));
        return Ok(Some(root.to_string()));
    };
    let array = prop.array_value().ok_or_else(not_a_list)?;
    let mut matching: Vec<CstNode> = Vec::new();
    for element in array.elements() {
        let name = element.as_string_lit().and_then(|s| s.decoded_value().ok());
        match name {
            Some(name) if name == member => matching.push(element),
            Some(_) => {}
            None => return Err(not_a_list()),
        }
    }
    if present == !matching.is_empty() {
        return Ok(None);
    }
    if present {
        array.append(CstInputValue::String(member.to_string()));
    } else {
        matching.into_iter().for_each(CstNode::remove);
    }
    Ok(Some(root.to_string()))
}

/// The last property of that name: serde_json and the engines read a key
/// written twice as its last value.
fn last_prop(object: &CstObject, name: &str) -> Option<CstObjectProp> {
    object.properties().into_iter().rev().find(|prop| prop.decoded_name().as_deref() == Some(name))
}

/// The receipt with that id, and its key where it has one.
fn stored(backups: &Path, receipt_id: &str) -> Option<(Receipt, Option<KeyEdit>)> {
    listed_with_keys(backups)
        .into_iter()
        .find(|(receipt, _, _)| receipt.id == receipt_id)
        .map(|(receipt, key, _)| (receipt, key))
}

/// Every receipt in the backups folder, newest first.
///
/// A folder that is not there has none. A receipt file that cannot be read,
/// does not parse, or is not named for its own path and time is skipped.
pub fn latest_receipts(backups: &Path) -> Vec<Receipt> {
    listed(backups).into_iter().map(|(receipt, _)| receipt).collect()
}

/// What the newest write named `what` replaced, when the file still holds
/// exactly what that write left. `None` once anything else has touched it,
/// or when the kept copy is gone or altered.
pub fn replaced_if_untouched(path: &Path, current: &str, what: &str, backups: &Path) -> Option<String> {
    let real = fs::canonicalize(path).ok()?;
    let receipt = latest_receipts(backups)
        .into_iter()
        .find(|receipt| receipt.what == what && Path::new(&receipt.path) == real)?;
    if receipt.after_sha256 != sha256_hex(current.as_bytes()) {
        return None;
    }
    read_copy(&receipt, receipt.backup_file.as_deref()?, backups).ok()
}

/// The file being replaced, as it is on disk now.
struct Original {
    bytes: Vec<u8>,
    /// Its permission bits.
    mode: u32,
}

/// `<data>/commands`.
pub fn command_receipts_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("commands")
}

// shortcut: command receipts are never swept; add KEPT_AT_LEAST_MS's rule when <data>/commands grows past a few hundred files.

/// The uuid in a `cmd:<uuid>` id, or `None`. The uuid names a file, so this is
/// the trust boundary: it is canonical text or nothing.
fn command_uuid(id: &str) -> Option<String> {
    prefixed_uuid(id, "cmd:")
}

/// The uuid in a `<prefix><uuid>` id, or `None`: canonical lowercase hyphenated text or nothing.
pub(crate) fn prefixed_uuid(id: &str, prefix: &str) -> Option<String> {
    let uuid = uuid::Uuid::parse_str(id.strip_prefix(prefix)?).ok()?;
    let canonical = uuid.hyphenated().to_string();
    (id == format!("{prefix}{canonical}")).then_some(canonical)
}

/// Writes `<dir>/<uuid>.json`, 0600 in a 0700 folder, temp file and rename.
/// Callers record before they reply. A relative `dir`, or an id that is not
/// `cmd:<uuid>`, is refused and nothing is written. The 0700 mode is for a
/// folder this call creates; one that already exists keeps its own.
pub fn record_command(dir: &Path, receipt: &CommandReceipt) -> Result<(), ApplyError> {
    if !dir.is_absolute() {
        return Err(ApplyError::Write(PATH_NOT_ABSOLUTE.to_string()));
    }
    let Some(uuid) = command_uuid(&receipt.id) else {
        return Err(ApplyError::Write(NO_COMMAND_RECEIPT.to_string()));
    };
    let bytes = serde_json::to_vec_pretty(receipt)
        .map_err(|_| ApplyError::Write(NO_COMMAND_RECEIPT.to_string()))?;
    DirBuilder::new()
        .recursive(true)
        .mode(PRIVATE_FOLDER)
        .create(dir)
        .map_err(|error| ApplyError::Backup(note(NO_COMMAND_RECEIPT, &error)))?;
    write_atomic(&dir.join(format!("{uuid}.json")), &bytes, PRIVATE_FILE)
        .map_err(|error| ApplyError::Write(note(NO_COMMAND_RECEIPT, &error)))
}

/// `None` unless `id` is `cmd:<uuid>` with a uuid that parses, checked before
/// any filesystem call, and the file's own `id` is that id.
pub fn load_command(dir: &Path, id: &str) -> Option<CommandReceipt> {
    let uuid = command_uuid(id)?;
    let receipt: CommandReceipt =
        serde_json::from_slice(&fs::read(dir.join(format!("{uuid}.json"))).ok()?).ok()?;
    (receipt.id == id).then_some(receipt)
}

/// Every receipt, newest first, equal times by id. Skips files that don't
/// parse, names that aren't `<uuid>.json`, and files whose `id` isn't their name.
pub fn command_receipts(dir: &Path) -> Vec<CommandReceipt> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut found: Vec<CommandReceipt> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let uuid = name.strip_suffix(".json")?;
            load_command(dir, &format!("cmd:{uuid}"))
        })
        .collect();
    found.sort_by(|a, b| b.at_ms.cmp(&a.at_ms).then_with(|| a.id.cmp(&b.id)));
    found
}

/// Read the real file, and refuse unless it holds exactly `expected`.
fn read_for_replacing(real: &Path, expected: &[u8]) -> Result<Original, ApplyError> {
    let unreadable = |error: io::Error| match error.kind() {
        // Gone between the look and the read.
        io::ErrorKind::NotFound => ApplyError::ChangedSinceRead,
        _ => ApplyError::Write(note(UNREADABLE, &error)),
    };
    let bytes = fs::read(real).map_err(unreadable)?;
    if bytes != expected {
        return Err(ApplyError::ChangedSinceRead);
    }
    let mode = fs::metadata(real).map_err(unreadable)?.permissions().mode() & 0o777;
    Ok(Original { bytes, mode })
}

/// What one write left in the backups folder.
struct Kept {
    receipt: Receipt,
    receipt_file: PathBuf,
    backup_file: Option<PathBuf>,
}

impl Kept {
    /// For a write that did not happen: nothing should say it did.
    fn discard(&self) {
        if let Some(backup) = &self.backup_file {
            let _ = fs::remove_file(backup);
        }
        let _ = fs::remove_file(&self.receipt_file);
    }
}

/// Copy `before` into the backups folder and write the receipt beside it.
/// With no `before` (the write creates the file) only the receipt is written.
fn keep(
    backups: &Path,
    real: &str,
    before: Option<&[u8]>,
    after_sha256: String,
    at_ms: i64,
    what: &str,
    key: Option<&KeyEdit>,
) -> Result<Kept, ApplyError> {
    DirBuilder::new()
        .recursive(true)
        .mode(PRIVATE_FOLDER)
        .create(backups)
        .map_err(|error| ApplyError::Backup(note(NO_BACKUPS_FOLDER, &error)))?;

    let first = at_ms.max(0);
    for stamp in first..first + STAMPS_TRIED {
        let name = kept_name(real, stamp, before.is_some());
        let receipt_file = backups.join(format!("{name}{RECEIPT_SUFFIX}"));
        let backup_file = before.map(|_| backups.join(&name));

        // `create_new` on both: a name already in the folder belongs to
        // another write in this millisecond, and is never written over.
        if let (Some(file), Some(bytes)) = (&backup_file, before) {
            match write_new(file, bytes) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => {
                    let _ = fs::remove_file(file);
                    return Err(ApplyError::Backup(note(NO_BACKUP, &error)));
                }
            }
        }
        let receipt = Receipt {
            id: uuid::Uuid::new_v4().to_string(),
            path: real.to_string(),
            backup_file: backup_file.as_ref().map(|_| name.clone()),
            before_sha256: before.map(sha256_hex).unwrap_or_default(),
            after_sha256: after_sha256.clone(),
            at_ms: stamp,
            what: what.to_string(),
        };
        let kept = Kept { receipt, receipt_file, backup_file };
        let json = match key {
            Some(key) => {
                serde_json::to_vec_pretty(&KeyReceipt { receipt: kept.receipt.clone(), key: key.clone() })
            }
            None => serde_json::to_vec_pretty(&kept.receipt),
        }
        .map_err(|_| ApplyError::Backup(NO_RECEIPT.to_string()));
        match json.map(|json| write_new(&kept.receipt_file, &json)) {
            Ok(Ok(())) => return Ok(kept),
            Ok(Err(error)) if error.kind() == io::ErrorKind::AlreadyExists => {
                // The receipt's name is taken and is not ours to remove.
                if let Some(backup) = &kept.backup_file {
                    let _ = fs::remove_file(backup);
                }
            }
            Ok(Err(error)) => {
                kept.discard();
                return Err(ApplyError::Backup(note(NO_RECEIPT, &error)));
            }
            Err(error) => {
                kept.discard();
                return Err(error);
            }
        }
    }
    Err(ApplyError::Backup(NO_FREE_NAME.to_string()))
}

/// The name a write's backup has in the backups folder, or, for a write that
/// created the file, the name its receipt has before `.receipt.json`. A pure
/// function of the path, the time and which of the two it is: a receipt file
/// is listed only when its name is the one its contents give.
fn kept_name(real: &str, at_ms: i64, has_backup: bool) -> String {
    let safe = |part: Option<&std::ffi::OsStr>, fallback: &str| -> String {
        let text = part.map(|part| part.to_string_lossy().into_owned()).unwrap_or_default();
        let text: String = text
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' })
            .collect();
        if text.is_empty() { fallback.to_string() } else { text }
    };
    let path = Path::new(real);
    let base = safe(path.file_name(), "file");
    let hash = &sha256_hex(real.as_bytes())[..10];
    if has_backup {
        let ext = safe(path.extension(), "json");
        format!("config-{base}-{at_ms:014}-{hash}.{ext}")
    } else {
        format!("created-{base}-{at_ms:014}-{hash}")
    }
}

/// Every receipt file that reads as a receipt and is named for its contents,
/// newest first, with its file name.
fn listed(backups: &Path) -> Vec<(Receipt, String)> {
    listed_with_keys(backups).into_iter().map(|(receipt, _, name)| (receipt, name)).collect()
}

/// `listed`, with the key a key-level write recorded.
fn listed_with_keys(backups: &Path) -> Vec<(Receipt, Option<KeyEdit>, String)> {
    let Ok(entries) = fs::read_dir(backups) else { return Vec::new() };
    let mut found: Vec<(Receipt, Option<KeyEdit>, String)> = entries
        .flatten()
        .filter_map(|entry| {
            let file_name = entry.file_name().to_str()?.to_string();
            let stem = file_name.strip_suffix(RECEIPT_SUFFIX)?;
            let text = fs::read_to_string(entry.path()).ok()?;
            let Stored { receipt, key } = serde_json::from_str(&text).ok()?;
            let has_backup = receipt.backup_file.is_some();
            let named_for_its_contents = stem == kept_name(&receipt.path, receipt.at_ms, has_backup);
            let beside_its_backup = receipt.backup_file.as_deref().map_or(true, |name| name == stem);
            (named_for_its_contents && beside_its_backup).then_some((receipt, key, file_name))
        })
        .collect();
    // Two files written in one millisecond tie; the name settles it the same
    // way every time.
    found.sort_by(|a, b| b.0.at_ms.cmp(&a.0.at_ms).then_with(|| b.2.cmp(&a.2)));
    found
}

/// Keep the newest `KEPT_PER_FILE` backups of one file, and every copy
/// younger than `KEPT_AT_LEAST_MS`. Everything else of that file's goes, each
/// backup with its receipt; a future-dated receipt is never old. Best effort:
/// a file that cannot be deleted is tried again after the next write.
fn evict(backups: &Path, real: &str) {
    let (mut held, now) = (0, now_ms());
    for (receipt, receipt_file) in listed(backups) {
        if receipt.path != real {
            continue;
        }
        if held < KEPT_PER_FILE {
            held += usize::from(receipt.backup_file.is_some());
            continue;
        }
        if now - receipt.at_ms <= KEPT_AT_LEAST_MS {
            continue;
        }
        // The backup first: a receipt left without one says so when asked,
        // and a backup left without its receipt would never be found again.
        if let Some(name) = &receipt.backup_file {
            let _ = fs::remove_file(backups.join(name));
        }
        let _ = fs::remove_file(backups.join(receipt_file));
    }
}

/// Remove a file that still holds `expected`, keeping a copy and a receipt.
/// This is the Undo of a write that created the file.
fn remove_keeping_a_copy(
    path: &Path,
    expected: &[u8],
    backups: &Path,
    what: &str,
) -> Result<Receipt, ApplyError> {
    let real = fs::canonicalize(path)
        .map_err(|error| ApplyError::Write(note(PATH_UNRESOLVED, &error)))?;
    let real_text = real.to_str().ok_or_else(|| ApplyError::Write(PATH_NOT_UTF8.to_string()))?;
    let original = read_for_replacing(&real, expected)?;
    let kept = keep(backups, real_text, Some(&original.bytes), String::new(), now_ms(), what, None)?;
    if let Err(error) = fs::remove_file(&real) {
        kept.discard();
        return Err(ApplyError::Write(note(NOT_REMOVED, &error)));
    }
    evict(backups, real_text);
    Ok(kept.receipt)
}

/// Write `bytes` to a temp file beside `real`, then rename it over `real`.
/// The temp file is gone when this returns, whichever way it returns.
pub(crate) fn write_atomic(real: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
    let (Some(folder), Some(name)) = (real.parent(), real.file_name()) else {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    };
    let temp = folder.join(format!(
        ".{}.{}.{}.tmp",
        name.to_string_lossy(),
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    let written = (|| {
        // Made with the mode, so there is no moment at which the text sits in
        // a file more open than the one it replaces. The process umask can
        // only take bits away from that, so the exact bits are set on the
        // still-empty file before the text goes in.
        let mut file = OpenOptions::new().write(true).create_new(true).mode(mode).open(&temp)?;
        file.set_permissions(Permissions::from_mode(mode))?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, real)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written
}

/// Create a private file that must not exist yet, and sync it.
fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file: File =
        OpenOptions::new().write(true).create_new(true).mode(PRIVATE_FILE).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn remove_if_there(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn parses(text: &str, format: Format) -> bool {
    match format {
        Format::Jsonc => serde_json::from_str::<serde_json::Value>(&strip_jsonc(text)).is_ok(),
        Format::StrictJson => serde_json::from_str::<serde_json::Value>(text).is_ok(),
        Format::Toml => toml::from_str::<toml::Table>(text).is_ok(),
    }
}

pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis() as i64)
        .unwrap_or_default()
}

/// One of this module's sentences and the kind of I/O error behind it. The
/// kind is a name such as `PermissionDenied`: no path, and nothing from a file.
fn note(sentence: &str, error: &io::Error) -> String {
    format!("{sentence} ({:?})", error.kind())
}
