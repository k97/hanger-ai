//! Recent changes: every write Hanger made to an engine's configuration,
//! newest first, in one list.
//!
//! Four sources are merged: `apply`'s receipts (a file's flag or a key's list
//! member), the servers Hanger keeps for Claude Code, the skills it keeps and
//! the command receipts of writes made through a vendor's own CLI.
//! A receipt's `what` is an id string such as `codex · beta · off`; it is
//! parsed here and never sent on, so no field below carries it raw.
//!
//! `undo` and `restore` take only `file:<uuid>`. `apply` lists receipts in
//! Hanger's own backups folder and checks each is named for its contents, so
//! an id that is not one of those finds nothing. A kept entry is undone by
//! `undo_mcp_switch` or `undo_skill_switch`, which know how.

use serde::Serialize;

use crate::mcp::discover::engine_display_name;
use crate::mcp::registry::host_by_id;
use crate::mcp::switch::context::STASH_KEY;
use crate::mcp::switch::apply::{self, HistoryEntry};
use crate::mcp::switch::ops::{self, SwitchFailure, SwitchPlaces};
use crate::preferences::sanitise_path;
use crate::skill_source::undo;
use crate::skill_switch::ops::{self as skill_ops, SkillPlaces, KEPT_SKILL_KEY};

const FILE: &str = "file:";
const KEPT: &str = "kept:";
const SEP: &str = " · ";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeSource {
    File,
    Key,
    KeptServer,
    KeptSkill,
    /// A write made through a vendor's own CLI: "cmd:<uuid>".
    VendorCli,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    On,
    Off,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Via {
    Switch,
    Undo,
    Restore,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecentChange {
    /// File and Key: "file:<uuid>". KeptServer: "kept:<stash id>" (for
    /// undo_mcp_switch). KeptSkill: "kept:<uuid>" (for undo_skill_switch).
    pub id: String,
    pub source: ChangeSource,
    pub at_ms: i64,
    pub engine_id: Option<String>,
    pub engine_name: Option<String>,
    /// The server's or skill's name.
    pub name: Option<String>,
    pub direction: Direction,
    pub via: Via,
    /// sanitise_path of the real file; "" for kept entries.
    pub path: String,
    /// Key receipts under "projects": sanitise_path(key_path[1]).
    pub project: Option<String>,
    /// A vendor row's verb, the receipt's second `what` segment ("disable",
    /// "install"); `None` for every other row.
    pub verb: Option<String>,
    pub undoable: bool,
    /// An install whose Undo moved its folder aside and left it there: Redo puts it back. Sent only when true.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub redoable: bool,
    pub restorable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecentChanges {
    pub changes: Vec<RecentChange>,
    pub count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecentReply {
    pub receipt_id: String,
    pub changes: RecentChanges,
}

/// What a receipt's `what` says (segments after the third, such as
/// `in project`, are ignored): `(engine_id, name, direction, via)`.
fn parse_what(what: &str) -> (Option<&'static str>, Option<String>, Direction, Via) {
    let (mut rest, mut undos, mut restored, mut via) = (what, 0, false, Via::Switch);
    loop {
        if let Some(next) = rest.strip_prefix("undo · ") {
            if undos == 0 && !restored {
                via = Via::Undo;
            }
            (rest, undos) = (next, undos + 1);
        } else if let Some(next) = rest.strip_prefix("restore · ") {
            if undos == 0 && !restored {
                via = Via::Restore;
            }
            (rest, restored) = (next, true);
        } else {
            break;
        }
    }
    let parts: Vec<&str> = rest.split(SEP).collect();
    let engine = parts.first().and_then(|id| host_by_id(id)).map(|host| host.id);
    let Some(engine) = engine.filter(|_| parts.len() >= 3) else {
        return (None, None, Direction::Unknown, via);
    };
    let direction = match (parts[2], restored) {
        (_, true) => Direction::Unknown,
        ("on", _) => if undos % 2 == 1 { Direction::Off } else { Direction::On },
        ("off", _) => if undos % 2 == 1 { Direction::On } else { Direction::Off },
        _ => Direction::Unknown,
    };
    (Some(engine), Some(parts[1].to_string()), direction, via)
}

fn from_receipt(entry: HistoryEntry) -> RecentChange {
    let HistoryEntry { receipt, key, undoable, restorable } = entry;
    let (engine, name, direction, via) = parse_what(&receipt.what);
    let project = key
        .as_ref()
        .filter(|edit| edit.key_path.first().map(String::as_str) == Some("projects"))
        .and_then(|edit| edit.key_path.get(1))
        .map(|path| sanitise_path(path));
    RecentChange {
        id: format!("{FILE}{}", receipt.id),
        source: if key.is_some() { ChangeSource::Key } else { ChangeSource::File },
        at_ms: receipt.at_ms,
        engine_id: engine.map(String::from),
        engine_name: engine.map(engine_display_name),
        name,
        direction,
        via,
        path: sanitise_path(&receipt.path),
        project,
        verb: None,
        undoable,
        redoable: false,
        restorable,
    }
}

/// A command receipt's `what`, "<engine or tool> · <verb> · <name>": the verb
/// is second here, not the on/off a switch receipt carries, and `verb` holds
/// it. The engine is set only for a registry host id.
fn from_command(receipt: apply::CommandReceipt, data_dir: &std::path::Path) -> RecentChange {
    let mut parts = receipt.what.split(SEP);
    let engine = parts.next().and_then(host_by_id).map(|host| host.id);
    let verb = parts.next().map(String::from);
    let name = parts.next().map(String::from);
    let install = undo::reverse_record_id(&receipt.reverse_args).filter(|_| receipt.program == apply::ReverseProgram::SkillInstall);
    RecentChange {
        // An install's receipt reads its record too: once undone, a retry could not succeed.
        undoable: crate::vendor_cli::can_undo(&receipt) && (receipt.program != apply::ReverseProgram::SkillInstall || install.is_some_and(|id| undo::is_live(data_dir, id))),
        redoable: install.is_some_and(|id| undo::is_redoable(data_dir, id)),
        id: receipt.id,
        source: ChangeSource::VendorCli,
        at_ms: receipt.at_ms,
        engine_id: engine.map(String::from),
        engine_name: engine.map(engine_display_name),
        name,
        direction: Direction::Unknown,
        via: Via::Switch,
        path: String::new(),
        project: None,
        verb,
        restorable: false,
    }
}

/// Every change, newest first.
pub fn list(switch: &SwitchPlaces, skills: &SkillPlaces) -> RecentChanges {
    let mut changes: Vec<RecentChange> = apply::history(&switch.backups).into_iter().map(from_receipt).collect();
    for server in ops::kept_off_for(switch).servers {
        let id = server.key.strip_prefix(STASH_KEY).unwrap_or(&server.key);
        changes.push(RecentChange {
            id: format!("{KEPT}{id}"),
            source: ChangeSource::KeptServer,
            at_ms: server.at_ms,
            engine_name: Some(engine_display_name(&server.engine_id)),
            engine_id: Some(server.engine_id),
            name: Some(server.name),
            direction: Direction::Off,
            via: Via::Switch,
            path: String::new(),
            project: None,
            verb: None,
            undoable: true,
            redoable: false,
            restorable: false,
        });
    }
    for skill in skill_ops::kept_for(skills).skills {
        let id = skill.key.strip_prefix(KEPT_SKILL_KEY).unwrap_or(&skill.key);
        changes.push(RecentChange {
            id: format!("{KEPT}{id}"),
            source: ChangeSource::KeptSkill,
            at_ms: skill.at_ms,
            engine_id: None,
            engine_name: None,
            name: Some(skill.name),
            direction: Direction::Off,
            via: Via::Switch,
            path: String::new(),
            project: None,
            verb: None,
            undoable: !skill.interrupted && !skill.back_in_store,
            redoable: false,
            restorable: false,
        });
    }
    // Refused on the read side too: `record_command` never writes under a relative dir.
    if switch.data_dir().is_absolute() {
        changes.extend(apply::command_receipts(&apply::command_receipts_dir(switch.data_dir())).into_iter().map(|receipt| from_command(receipt, switch.data_dir())));
    }
    // Stable, so receipts that share a millisecond keep `history`'s order.
    changes.sort_by(|a, b| b.at_ms.cmp(&a.at_ms));
    RecentChanges { count: changes.len(), changes }
}

fn receipt_id(id: &str) -> Result<&str, SwitchFailure> {
    id.strip_prefix(FILE).ok_or(SwitchFailure::NotUndoable)
}

fn reply(switch: &SwitchPlaces, skills: &SkillPlaces, receipt: apply::Receipt) -> RecentReply {
    RecentReply { receipt_id: format!("{FILE}{}", receipt.id), changes: list(switch, skills) }
}

/// Take a `file:<uuid>` change back.
pub fn undo(switch: &SwitchPlaces, skills: &SkillPlaces, id: &str) -> Result<RecentReply, SwitchFailure> {
    let receipt = apply::undo(receipt_id(id)?, &switch.backups)?;
    Ok(reply(switch, skills, receipt))
}

/// Put back the copy a `file:<uuid>` change kept.
pub fn restore(switch: &SwitchPlaces, skills: &SkillPlaces, id: &str) -> Result<RecentReply, SwitchFailure> {
    let receipt = apply::restore_backup(receipt_id(id)?, &switch.backups)?;
    Ok(reply(switch, skills, receipt))
}
