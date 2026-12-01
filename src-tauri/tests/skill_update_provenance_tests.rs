//! Provenance for an Update (plan 2026-12-01, S2b.1, 4.4 "Provenance" and "Update"): what the inspector learns about a skill Hanger
//! installed (where it came from, and whether its folder is still what was installed), and what an Update of it needs first.
//! Every folder here is made in a throwaway home by the installer itself; nothing reaches the network.

mod swap_support;

use std::fs;
use std::os::unix::fs::PermissionsExt;

use swap_support::*;
use tauri_app_lib::skill_source::records::{self, UpdateRefusal};
use tauri_app_lib::skill_switch::ops::switch_off;

#[test]
fn a_record_whose_files_changed_is_reported_changed_locally() {
    let fx = Fx::new();
    fx.install_v1();
    let rows = || records::source_rows(&fx.records(), &fx.places.skills.store);

    let first = rows();
    assert_eq!(first.len(), 1);
    assert_eq!((first[0].source.name.as_str(), first[0].source.repo.as_str(), first[0].source.commit.as_str()), (NAME, REPO, COMMIT_1));
    assert!(!first[0].changed_locally, "as installed, it is not changed");

    // Finder's own file is not the person's change.
    fs::write(fx.store_dir().join(".DS_Store"), b"finder").unwrap();
    assert!(!rows()[0].changed_locally, "a .DS_Store is not a change");

    // A byte of a file is.
    fs::write(fx.store_dir().join("SKILL.md"), b"edited by hand\n").unwrap();
    assert!(rows()[0].changed_locally, "an edited file is changed locally");
}

#[test]
fn a_chmod_on_a_script_counts_as_changed_locally() {
    let fx = Fx::new();
    fx.install_v1();
    let script = fx.store_dir().join("scripts/run.sh");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(records::source_rows(&fx.records(), &fx.places.skills.store)[0].changed_locally, "the mode bit is in the fingerprint");
}

#[test]
fn a_new_file_or_a_removed_file_counts_as_changed_locally() {
    let fx = Fx::new();
    fx.install_v1();
    fs::write(fx.store_dir().join("extra.md"), b"mine").unwrap();
    assert!(records::source_rows(&fx.records(), &fx.places.skills.store)[0].changed_locally);
    fs::remove_file(fx.store_dir().join("extra.md")).unwrap();
    assert!(!records::source_rows(&fx.records(), &fx.places.skills.store)[0].changed_locally, "back to the install's bytes");
    fs::remove_file(fx.store_dir().join("scripts/run.sh")).unwrap();
    assert!(records::source_rows(&fx.records(), &fx.places.skills.store)[0].changed_locally);
}

#[test]
fn a_skill_that_is_not_in_the_store_makes_no_claim_about_local_changes() {
    let fx = Fx::new();
    fx.install_v1();
    switch_off(&fx.places.skills, &[], NAME).expect("the skill goes off into the keep");
    let rows = records::source_rows(&fx.records(), &fx.places.skills.store);
    assert_eq!(rows.len(), 1, "its record still says where it came from");
    assert!(!rows[0].changed_locally);
}

#[test]
fn an_update_for_a_skill_in_the_keep_answers_not_in_store() {
    let fx = Fx::new();
    fx.install_v1();
    assert!(records::update_target(&fx.records(), &fx.places.skills.store, NAME).is_ok(), "in the store, it can be updated");

    switch_off(&fx.places.skills, &[], NAME).expect("the skill goes off into the keep");
    let refused = records::update_target(&fx.records(), &fx.places.skills.store, NAME).unwrap_err();
    assert_eq!(refused, UpdateRefusal::NotInStore);
    assert_eq!(refused.code(), "not_in_store");
}

#[test]
fn a_name_with_no_record_has_no_update_target() {
    let fx = Fx::new();
    fs::create_dir_all(fx.store_dir()).unwrap();
    fs::write(fx.store_dir().join("SKILL.md"), b"by hand").unwrap();
    let refused = records::update_target(&fx.records(), &fx.places.skills.store, NAME).unwrap_err();
    assert_eq!(refused, UpdateRefusal::NoRecord);
    assert_eq!(refused.code(), "no_record");
    // And a name that could not be a folder is no record either.
    assert_eq!(records::update_target(&fx.records(), &fx.places.skills.store, "../x").unwrap_err(), UpdateRefusal::NoRecord);
}

#[test]
fn an_undone_install_has_no_update_target() {
    let fx = Fx::new();
    let (_, done) = fx.install_v1();
    tauri_app_lib::skill_source::undo::undo_install(&fx.places.skills, &fx.data, &[], &done.record_id).expect("undo");
    assert_eq!(records::update_target(&fx.records(), &fx.places.skills.store, NAME).unwrap_err(), UpdateRefusal::NoRecord);
}

#[test]
fn the_real_skills_folder_is_not_touched() {
    // The throwaway home is not `$HOME`: nothing above wrote to the person's own `~/.agents/skills`.
    let real = std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".agents/skills"));
    let before = real.as_ref().and_then(|p| fs::metadata(p).ok()).and_then(|m| m.modified().ok());
    let fx = Fx::new();
    fx.install_v1();
    let after = real.as_ref().and_then(|p| fs::metadata(p).ok()).and_then(|m| m.modified().ok());
    assert_eq!(before, after);
}

#[test]
fn a_row_carries_the_store_folder_it_is_read_from() {
    // The webview matches the selected folder to its record by this path, so a project's folder of the same name never does.
    let fx = Fx::new();
    fx.install_v1();
    let rows = records::source_rows(&fx.records(), &fx.places.skills.store);
    assert_eq!(rows[0].path, fx.store_dir().to_string_lossy());
    let json = serde_json::to_value(&rows[0]).unwrap();
    assert_eq!(json["path"].as_str(), fx.store_dir().to_str());
    assert!(json["name"] == NAME && json["changed_locally"] == false, "the row stays flat: {json}");
}
