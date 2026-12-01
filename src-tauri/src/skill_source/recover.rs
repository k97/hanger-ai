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

use std::fs;
use std::path::Path;

use super::install::{receipt_id_of, write_receipt};
use super::records;
use crate::mcp::switch::apply::{command_receipts_dir, load_command};
use crate::skill_switch::ops::SkillPlaces;
use crate::skill_switch::tree::fingerprint;

/// How old a staging folder must be before the sweep takes it: a proposal waits ten minutes, so a day is a run long dead.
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
}

pub fn at_start(places: &SkillPlaces, data_dir: &Path, now_ms: i64) -> Recovered {
    let mut did = Recovered::default();
    installs(places, data_dir, now_ms, &mut did);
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
