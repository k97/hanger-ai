//! An Update in Recent changes and through the receipt program (plan 2026-12-01, S2b.3): its row says "update" and offers Undo
//! exactly while the Update stands; the install it replaced offers none; and an Undo whose backup is gone answers `backup_gone`
//! all the way up, not `not_undoable`.

mod swap_support;

use std::fs;

use swap_support::*;
use tauri_app_lib::mcp::switch::apply::{command_receipts_dir, load_command};
use tauri_app_lib::skill_source::install::receipt_id_of;
use tauri_app_lib::skill_source::swap::{journal_dir, update};
use tauri_app_lib::skill_source::undo::undo_install;
use tauri_app_lib::vendor_cli::{undo, Cli, UndoContext, VendorFailure};

fn ctx(fx: &Fx) -> UndoContext {
    UndoContext {
        gh: Cli { program: None, path_env: String::new() },
        claude: Cli { program: None, path_env: String::new() },
        places: fx.places.skills.clone(),
        projects: vec![],
        receipts: command_receipts_dir(&fx.data),
    }
}

fn rows(fx: &Fx) -> Vec<tauri_app_lib::recent::RecentChange> {
    tauri_app_lib::recent::list(&fx.places.switch, &fx.places.skills).changes.into_iter().filter(|c| matches!(c.verb.as_deref(), Some("install" | "update"))).collect()
}

fn row_of<'a>(rows: &'a [tauri_app_lib::recent::RecentChange], record: &str) -> &'a tauri_app_lib::recent::RecentChange {
    let id = receipt_id_of(record);
    rows.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("no row for {id}"))
}

#[test]
fn an_update_has_its_own_row_and_the_replaced_install_has_no_undo() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let v2 = fx.stage_v2();
    let b = update(&fx.places.skills, &fx.data, &a.record_id, &v2.request(), now()).unwrap();
    let all = rows(&fx);
    let (install, newer) = (row_of(&all, &a.record_id), row_of(&all, &b.record_id));
    assert_eq!(install.verb.as_deref(), Some("install"));
    assert_eq!(newer.verb.as_deref(), Some("update"), "Recent changes says Updated, not Installed");
    assert_eq!(newer.name.as_deref(), Some(NAME));
    assert!(newer.undoable && !newer.redoable, "the Update can be taken back; Redo is the install's alone");
    assert!(!install.undoable, "the install it replaced is not what is in the store: an Undo of it would move the new folder");

    undo_install(&fx.places.skills, &fx.data, &[], &b.record_id).unwrap();
    let all = rows(&fx);
    assert!(!row_of(&all, &b.record_id).undoable && !row_of(&all, &b.record_id).redoable, "taken back, and nothing offers it again");
    assert!(row_of(&all, &a.record_id).undoable, "the install is what is in the store again");
}

#[tokio::test]
async fn the_receipt_program_takes_an_update_back() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let before = tree_of(&fx.store_dir());
    let b = update(&fx.places.skills, &fx.data, &a.record_id, &fx.stage_v2().request(), now()).unwrap();
    let receipt = load_command(&command_receipts_dir(&fx.data), b.receipt_id.as_deref().unwrap()).unwrap();
    let reply = undo(&receipt, &ctx(&fx)).await.expect("undone");
    assert!(reply.install.is_some_and(|u| u.backup.is_some()), "the notice can say where the new folder went");
    assert_eq!(tree_of(&fx.store_dir()), before);
}

#[tokio::test]
async fn a_backup_that_is_gone_is_backup_gone_through_the_receipt_program() {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let b = update(&fx.places.skills, &fx.data, &a.record_id, &fx.stage_v2().request(), now()).unwrap();
    let new_tree = tree_of(&fx.store_dir());
    fs::remove_dir_all(journal_dir(&fx.data, &b.record_id).join(NAME)).unwrap();
    let receipt = load_command(&command_receipts_dir(&fx.data), b.receipt_id.as_deref().unwrap()).unwrap();
    let refused = undo(&receipt, &ctx(&fx)).await.unwrap_err();
    assert_eq!(refused, VendorFailure::BackupGone);
    assert_eq!(refused.code(), "backup_gone");
    assert_eq!(tree_of(&fx.store_dir()), new_tree, "the new files stay");
    // The row keeps its Undo: the refusal clears if the person puts the folder back, and the line says what is missing. (The plan's
    // "no button" would hide a retry that can succeed, and the line would never be shown.)
    let all = rows(&fx);
    assert!(row_of(&all, &b.record_id).undoable, "the record is still live, so the row still offers it");
}

#[tokio::test]
async fn the_receipt_program_says_already_gone_for_an_update_whose_folder_was_removed() {
    // The Recent changes row's Undo (`vendor_cli::undo`): Ok, with the facts the line is written from.
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let b = update(&fx.places.skills, &fx.data, &a.record_id, &fx.stage_v2().request(), now()).unwrap();
    fs::remove_dir_all(fx.store_dir()).unwrap();
    let receipt = load_command(&command_receipts_dir(&fx.data), b.receipt_id.as_deref().unwrap()).unwrap();
    let reply = undo(&receipt, &ctx(&fx)).await.expect("not a refusal");
    let found = reply.install.expect("the facts");
    assert!(found.already_gone && found.update, "{found:?}");
    assert!(found.backup.is_some_and(|p| p.ends_with(NAME)), "it says where the old version is");
    let all = rows(&fx);
    assert!(!row_of(&all, &b.record_id).undoable, "the Update's row has nothing left to take back");
    assert!(row_of(&all, &a.record_id).undoable, "the install is current again, and its own Undo clears the name");
}
