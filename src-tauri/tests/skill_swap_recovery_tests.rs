//! The start-up recovery for swaps, and the fault injection that proves it (plan 2026-12-01, S2b.4, R7). Each test runs the Update
//! (or the Undo of one) in a CHILD PROCESS, this test binary run again, with `HANGER_TEST_KILL_AT` set to a point; the child
//! `abort()`s there for real, and the parent runs the whole start-up pass (`recover::at_start`) on what it left. After every kill
//! point exactly one of the old and the new folder is at the store path, no temp file remains, and every journal is done or failed.
//!
//! What these are not: an abort keeps everything the process had handed the kernel, so none of this proves survival of a power cut
//! (plan R7 and section 11). The child does disk work only: the parent stages the bytes first, and nothing here uses a network.

mod swap_support;

use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use swap_support::*;
use tauri_app_lib::mcp::switch::apply::{command_receipts_dir, load_command};
use tauri_app_lib::mcp_server::places::server_places_in;
use tauri_app_lib::skill_source::install::receipt_id_of;
use tauri_app_lib::skill_source::pin::PinnedFile;
use tauri_app_lib::skill_source::records;
use tauri_app_lib::skill_source::recover::{at_start, Recovered};
use tauri_app_lib::skill_source::swap::{journal_dir, read_journal, update, Journal, Step, JOURNAL_WRITES, KILL_POINTS};
use tauri_app_lib::skill_source::undo::{backups_root, undo_install};
use tauri_app_lib::skill_switch::keep;

// ---- the child --------------------------------------------------------------------------------------------------------------

/// The child of every kill test: this test binary run again, with what to do in its environment. Run on its own it does nothing.
/// It updates, or undoes an Update, through the same functions the app calls, and the kill seam aborts it at the point the parent
/// named. If that point is never reached it simply finishes, which the parent notices.
#[test]
fn child_swap_then_abort() {
    let Ok(kind) = std::env::var("HANGER_CHILD_KIND") else { return };
    let (home, data) = (std::env::var("HANGER_CHILD_HOME").unwrap(), std::env::var("HANGER_CHILD_DATA").unwrap());
    let places = server_places_in(Path::new(&home), Path::new("/"), Path::new(&data));
    let record = std::env::var("HANGER_CHILD_RECORD").unwrap();
    match kind.as_str() {
        "update" => {
            let files: Vec<PinnedFile> = serde_json::from_str(&std::env::var("HANGER_CHILD_FILES").unwrap()).unwrap();
            let staged = Staged { staging: std::env::var("HANGER_CHILD_STAGING").unwrap(), commit: std::env::var("HANGER_CHILD_COMMIT").unwrap(), tree_sha: std::env::var("HANGER_CHILD_TREE").unwrap(), files };
            let name = std::env::var("HANGER_CHILD_NAME").unwrap_or_else(|_| NAME.to_string());
            let folder = std::env::var("HANGER_CHILD_FOLDER").unwrap_or_else(|_| FOLDER.to_string());
            let mut req = staged.request();
            req.name = &name;
            req.folder = &folder;
            let _ = update(&places.skills, &places.data_dir, &record, &req, now());
        }
        "undo" => {
            let _ = undo_install(&places.skills, &places.data_dir, &[], &record);
        }
        other => panic!("{other}"),
    }
    // The point was not reached: the process ends as an ordinary test.
}

fn run_child(fx: &Fx, kind: &str, record: &str, staged: Option<&Staged>, point: &str) -> ExitStatus {
    let mut child = Command::new(std::env::current_exe().unwrap());
    child
        .args(["--exact", "child_swap_then_abort", "--nocapture", "--test-threads=1"])
        .env("HANGER_TEST_KILL_AT", point)
        .env("HANGER_CHILD_KIND", kind)
        .env("HANGER_CHILD_HOME", &fx.home)
        .env("HANGER_CHILD_DATA", &fx.data)
        .env("HANGER_CHILD_RECORD", record);
    if let Some(s) = staged {
        child
            .env("HANGER_CHILD_STAGING", &s.staging)
            .env("HANGER_CHILD_COMMIT", &s.commit)
            .env("HANGER_CHILD_TREE", &s.tree_sha)
            .env("HANGER_CHILD_FILES", serde_json::to_string(&s.files).unwrap());
    }
    child.status().unwrap()
}

// ---- the scenarios ----------------------------------------------------------------------------------------------------------

type Tree = Vec<(String, Vec<u8>, u32)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Which {
    Old,
    New,
}

/// What the store holds when the swap began, and what it holds if the swap finished.
struct Scenario {
    fx: Fx,
    old: Tree,
    new: Tree,
    kind: &'static str,
    record: String,
    staged: Option<Staged>,
    /// The install the Update replaces (for the record checks).
    install: String,
}

/// What an install of the second version leaves in a store, byte for byte and mode for mode.
fn tree_of_v2() -> Tree {
    let twin = Fx::new();
    let v2 = twin.stage_v2();
    tauri_app_lib::skill_source::install::install(&twin.places.skills, &twin.data, &v2.request(), now()).unwrap();
    tree_of(&twin.store_dir())
}

fn update_scenario() -> Scenario {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let old = tree_of(&fx.store_dir());
    let staged = fx.stage_v2();
    Scenario { new: tree_of_v2(), old, kind: "update", record: a.record_id.clone(), install: a.record_id, staged: Some(staged), fx }
}

/// An Update that stands, whose Undo is the swap: "old" is the updated folder, "new" the install it comes back to.
fn undo_scenario() -> Scenario {
    let fx = Fx::new();
    let (_, a) = fx.install_v1();
    let back_to = tree_of(&fx.store_dir());
    let b = update(&fx.places.skills, &fx.data, &a.record_id, &fx.stage_v2().request(), now()).unwrap();
    let updated = tree_of(&fx.store_dir());
    Scenario { old: updated, new: back_to, kind: "undo", record: b.record_id, install: a.record_id, staged: None, fx }
}

/// Where a kill at `point` leaves the store once the start-up pass has run: the new folder if both renames had happened, else the old.
fn expected(point: &str) -> Which {
    if matches!(point, "after_rename_2" | "after_new_in" | "after_record" | "after_receipt") || point.starts_with("new_in.") || point.starts_with("done.") {
        Which::New
    } else {
        Which::Old
    }
}

fn all_points() -> Vec<String> {
    let mut points: Vec<String> = vec!["before_journal".into()];
    for write in JOURNAL_WRITES {
        points.extend((1..=4).map(|j| format!("{write}.j{j}")));
    }
    points.extend(KILL_POINTS.iter().filter(|p| **p != "before_journal").map(|p| p.to_string()));
    points
}

fn swap_dirs(fx: &Fx) -> Vec<PathBuf> {
    fs::read_dir(backups_root(&fx.data)).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default()
}

impl Scenario {
    /// Runs the child to `point` and asserts it was killed there (a signal, not a return).
    fn kill_at(&self, point: &str) {
        let status = run_child(&self.fx, self.kind, &self.record, self.staged.as_ref(), point);
        assert_eq!(status.signal(), Some(6), "the child was aborted at {point}: {status:?}");
    }

    fn recover(&self) -> Recovered {
        at_start(&self.fx.places.skills, &self.fx.data, now())
    }

    /// The invariants after recovery, whatever the point: one of the two folders at the store path and never none, no temp file
    /// anywhere, and every journal done or failed.
    fn invariants(&self, point: &str) -> Which {
        let store = self.fx.store_dir();
        assert!(fs::symlink_metadata(&store).is_ok_and(|m| m.is_dir()), "{point}: the store path is absent");
        let now_tree = tree_of(&store);
        let which = if now_tree == self.old {
            Which::Old
        } else if now_tree == self.new {
            Which::New
        } else {
            panic!("{point}: the store holds neither the old nor the new folder: {:?}", now_tree.iter().map(|t| &t.0).collect::<Vec<_>>());
        };
        assert_eq!(temp_files_under(&self.fx.data), Vec::<PathBuf>::new(), "{point}: a temp file remains");
        for dir in swap_dirs(&self.fx) {
            if let Some(journal) = read_journal(&dir) {
                assert!(matches!(journal.step, Step::Done | Step::Failed), "{point}: a journal is still {:?}", journal.step);
            } else {
                assert!(dir.join("receipt.json").exists(), "{point}: {} is a swap folder with no journal", dir.display());
            }
        }
        which
    }

    /// The records agree with the folder that is in the store.
    fn records_agree(&self, which: Which, point: &str) {
        let dir = self.fx.records();
        let current = records::current_records(&dir);
        assert_eq!(current.len(), 1, "{point}: one current record, not {current:?}");
        let commit = &current[0].commit;
        let is_update = self.kind == "update";
        match (is_update, which) {
            (true, Which::Old) | (false, Which::New) => assert_eq!(commit, COMMIT_1, "{point}"),
            (true, Which::New) | (false, Which::Old) => assert_eq!(commit, COMMIT_2, "{point}"),
        }
        if which == Which::New && is_update {
            assert!(load_command(&command_receipts_dir(&self.fx.data), &receipt_id_of(&current[0].id)).is_some(), "{point}: the completed Update has its receipt");
        }
    }
}

fn run_point(make: fn() -> Scenario, point: &str) {
    let s = make();
    s.kill_at(point);
    let first = s.recover();
    // No point of an Update or its Undo leads to `failed`: that is for a state Hanger's own steps cannot make. A loop that only
    // asked for "done or failed" would stay green with a recovery arm off (the S2b review, 2c), so it is asserted outright.
    assert_eq!(first.swaps_failed, 0, "{point}: recovery marked a swap failed");
    for dir in swap_dirs(&s.fx) {
        if let Some(journal) = read_journal(&dir) {
            assert_eq!(journal.step, Step::Done, "{point}: a journal that is not done");
        }
    }
    let which = s.invariants(point);
    assert_eq!(which, expected(point), "{point}");
    s.records_agree(which, point);
    // The pass is idempotent: a second start changes nothing.
    let (tree, journals) = (tree_of(&s.fx.store_dir()), swap_dirs(&s.fx).len());
    let again = s.recover();
    assert_eq!((again.swaps_completed, again.swaps_rolled_back, again.swaps_failed), (0, 0, 0), "{point}: a second pass found work");
    assert_eq!((tree_of(&s.fx.store_dir()), swap_dirs(&s.fx).len()), (tree, journals), "{point}");
    let _ = &s.install;
}

// ---- the plan's named kill points -------------------------------------------------------------------------------------------

#[test]
fn kill_before_the_journal_leaves_the_old_skill() {
    run_point(update_scenario, "before_journal");
    let s = update_scenario();
    s.kill_at("before_journal");
    assert!(swap_dirs(&s.fx).is_empty(), "nothing was made before the journal");
    assert_eq!(tree_of(&s.fx.store_dir()), s.old);
}

#[test]
fn kill_in_the_first_journal_write_at_each_of_j1_to_j4_leaves_the_old_skill_and_no_tmp() {
    for j in 1..=4 {
        let point = format!("planned.j{j}");
        let s = update_scenario();
        s.kill_at(&point);
        // A half-written or whole temp file may be on the disk: it is never read as a journal.
        assert_eq!(tree_of(&s.fx.store_dir()), s.old, "{point}: nothing had moved");
        s.recover();
        assert_eq!(s.invariants(&point), Which::Old, "{point}");
        assert!(swap_dirs(&s.fx).iter().all(|d| !d.join("journal.json.tmp").exists()), "{point}: the temp is gone");
        s.records_agree(Which::Old, &point);
    }
}

#[test]
fn kill_in_each_journal_advance_at_each_of_j1_to_j4_is_decided_from_the_filesystem() {
    for write in ["old_aside", "new_in", "done"] {
        for j in 1..=4 {
            run_point(update_scenario, &format!("{write}.j{j}"));
        }
    }
}

#[test]
fn recover_removes_a_stray_receipt_json_tmp_and_journal_json_tmp() {
    let s = update_scenario();
    let done = update(&s.fx.places.skills, &s.fx.data, &s.record, &s.staged.as_ref().unwrap().request(), now()).unwrap();
    let swap = journal_dir(&s.fx.data, &done.record_id);
    fs::write(swap.join("journal.json.tmp"), b"{\"half").unwrap();
    // A keep-style entry of the skill switch's own, with the receipt temp `keep::update` leaves when killed.
    let entry = backups_root(&s.fx.data).join("11111111-1111-4111-8111-111111111111");
    fs::create_dir_all(&entry).unwrap();
    fs::write(entry.join("receipt.json.tmp"), b"half").unwrap();
    s.recover();
    assert!(!swap.join("journal.json.tmp").exists() && !entry.join("receipt.json.tmp").exists());
    assert!(temp_files_under(&s.fx.data).is_empty());
    assert_eq!(read_journal(&swap).unwrap().step, Step::Done, "the journal itself was not touched");
}

#[test]
fn kill_after_the_journal_before_rename_1_leaves_the_old_skill_and_clears_the_journal() {
    run_point(update_scenario, "after_planned");
    let s = update_scenario();
    s.kill_at("after_planned");
    let r = s.recover();
    assert_eq!(r.swaps_rolled_back, 1, "nothing had moved, and the journal says so now");
    let journal = read_journal(&swap_dirs(&s.fx)[0]).unwrap();
    assert_eq!(journal.step, Step::Done);
}

#[test]
fn kill_after_rename_1_before_old_aside_is_rolled_back() {
    run_point(update_scenario, "after_rename_1");
    let s = update_scenario();
    s.kill_at("after_rename_1");
    assert!(!s.fx.store_dir().exists(), "the kill left the store path empty");
    let r = s.recover();
    assert_eq!(r.swaps_rolled_back, 1);
    assert_eq!(tree_of(&s.fx.store_dir()), s.old, "the old skill is back, byte for byte");
}

#[test]
fn kill_after_old_aside_is_rolled_back() {
    run_point(update_scenario, "after_old_aside");
}

#[test]
fn kill_after_rename_2_before_new_in_is_completed() {
    run_point(update_scenario, "after_rename_2");
    let s = update_scenario();
    s.kill_at("after_rename_2");
    assert_eq!(tree_of(&s.fx.store_dir()), s.new, "both folders had moved");
    assert_eq!(records::list(&s.fx.records()).len(), 1, "and the record was not written yet");
    let r = s.recover();
    assert_eq!(r.swaps_completed, 1);
    assert_eq!(records::list(&s.fx.records()).len(), 2, "the Update's record was written from the journal");
}

#[test]
fn kill_after_new_in_before_the_record_is_completed() {
    run_point(update_scenario, "after_new_in");
}

#[test]
fn kill_after_the_record_before_the_receipt_is_completed() {
    run_point(update_scenario, "after_record");
    let s = update_scenario();
    s.kill_at("after_record");
    let b = records::current_records(&s.fx.records());
    assert_eq!(b.len(), 1);
    assert!(load_command(&command_receipts_dir(&s.fx.data), &receipt_id_of(&b[0].id)).is_none(), "the receipt was not written");
    s.recover();
    assert!(load_command(&command_receipts_dir(&s.fx.data), &receipt_id_of(&b[0].id)).is_some(), "and is now");
}

#[test]
fn kill_after_the_receipt_before_done_is_marked_done() {
    run_point(update_scenario, "after_receipt");
    let s = update_scenario();
    s.kill_at("after_receipt");
    let journal = |s: &Scenario| -> Journal { read_journal(&swap_dirs(&s.fx).into_iter().find(|d| d.join("journal.json").exists()).unwrap()).unwrap() };
    assert_eq!(journal(&s).step, Step::NewIn, "the journal was behind the folders");
    s.recover();
    assert_eq!(journal(&s).step, Step::Done);
}

// ---- the Undo of an Update, the same walk -----------------------------------------------------------------------------------

#[test]
fn undo_update_survives_a_kill_at_every_point_it_has() {
    for point in all_points() {
        if point == "after_receipt" {
            // An Undo writes no receipt, so the point is never reached: the child finishes, and the swap simply stands.
            let s = undo_scenario();
            let status = run_child(&s.fx, s.kind, &s.record, None, &point);
            assert_eq!(status.signal(), None, "{point} is not a point of an Undo");
            assert_eq!(s.invariants(&point), Which::New);
            continue;
        }
        run_point(undo_scenario, &point);
    }
}

// ---- the loop ---------------------------------------------------------------------------------------------------------------

#[test]
fn after_every_kill_point_exactly_one_of_old_and_new_is_at_the_store_path_and_no_tmp_file_remains() {
    let points = all_points();
    assert_eq!(points.len(), 1 + 4 * JOURNAL_WRITES.len() + KILL_POINTS.len() - 1, "{points:?}");
    for point in &points {
        run_point(update_scenario, point);
    }
}

// ---- what recovery must not do ----------------------------------------------------------------------------------------------

#[test]
fn a_swap_folder_is_never_finished_as_an_undo() {
    // After rename 1 the old folder sits in a swap folder and the store path is empty: the skill switch's own recovery would
    // read that as a killed Undo and mark the install undone. The swap folder has no receipt, so it is not one of its entries.
    let s = update_scenario();
    s.kill_at("after_rename_1");
    assert!(keep::list(&backups_root(&s.fx.data)).is_empty(), "a swap folder is not a keep entry");
    s.recover();
    assert!(!records::load(&s.fx.records(), &s.install).unwrap().undone, "the install was not marked undone");
    assert_eq!(tree_of(&s.fx.store_dir()), s.old);
}

#[test]
fn an_unrecognised_state_is_left_alone_and_marked_failed() {
    let s = update_scenario();
    s.kill_at("after_old_aside");
    // Something else took the store path while Hanger was not running.
    fs::create_dir(s.fx.store_dir()).unwrap();
    fs::write(s.fx.store_dir().join("theirs.md"), b"a stranger's").unwrap();
    let theirs = tree_of(&s.fx.store_dir());
    let dir = swap_dirs(&s.fx).into_iter().find(|d| d.join("journal.json").exists()).unwrap();
    let backup = tree_of(&dir.join(NAME));
    let r = s.recover();
    assert_eq!((r.swaps_failed, r.swaps_completed, r.swaps_rolled_back), (1, 0, 0));
    assert_eq!(tree_of(&s.fx.store_dir()), theirs, "the stranger's folder is untouched");
    assert_eq!(tree_of(&dir.join(NAME)), backup, "and so is the old folder in its backup");
    assert_eq!(read_journal(&dir).unwrap().step, Step::Failed);
    // Marked, so the next start does not decide again.
    assert_eq!(s.recover().swaps_failed, 0);
}

#[test]
fn a_journal_that_does_not_parse_is_left_alone() {
    let s = update_scenario();
    s.kill_at("after_old_aside");
    let dir = swap_dirs(&s.fx).into_iter().find(|d| d.join("journal.json").exists()).unwrap();
    fs::write(dir.join("journal.json"), b"{ not json").unwrap();
    let r = s.recover();
    assert_eq!(r.swaps_failed, 1);
    assert_eq!(fs::read(dir.join("journal.json")).unwrap(), b"{ not json", "never repaired");
    assert!(!s.fx.store_dir().exists() && dir.join(NAME).is_dir(), "no folder was moved on a guess");
}

#[test]
fn a_journal_that_names_paths_it_could_not_have_made_moves_nothing() {
    let s = update_scenario();
    s.kill_at("after_old_aside");
    let dir = swap_dirs(&s.fx).into_iter().find(|d| d.join("journal.json").exists()).unwrap();
    let mut journal = read_journal(&dir).unwrap();
    // The store path aimed at a folder elsewhere on the same disk, whose bytes happen to be the old fingerprint.
    let elsewhere = s.fx.home.join("elsewhere").join(NAME);
    fs::create_dir_all(elsewhere.parent().unwrap()).unwrap();
    fs::rename(dir.join(NAME), &elsewhere).unwrap();
    journal.store = s.fx.home.join("elsewhere/other").to_string_lossy().into_owned();
    journal.backup = elsewhere.to_string_lossy().into_owned();
    fs::write(dir.join("journal.json"), serde_json::to_vec(&journal).unwrap()).unwrap();
    let before = tree_of(&elsewhere);
    let r = s.recover();
    assert_eq!(r.swaps_failed, 1);
    assert_eq!(tree_of(&elsewhere), before);
    assert!(!s.fx.home.join("elsewhere/other").exists() && !s.fx.store_dir().exists(), "nothing was renamed");
}

#[test]
fn if_nothing_is_left_at_the_store_path_or_in_the_backup_the_staged_folder_is_put_in_never_none() {
    // Not a state Hanger's own steps make: the person removed the folder set aside, with the store path empty. The new folder is
    // still whole in its staged copy, and the store is never left without the skill.
    let s = update_scenario();
    s.kill_at("after_old_aside");
    let dir = swap_dirs(&s.fx).into_iter().find(|d| d.join("journal.json").exists()).unwrap();
    fs::remove_dir_all(dir.join(NAME)).unwrap();
    let r = s.recover();
    assert_eq!(r.swaps_completed, 1);
    assert_eq!(tree_of(&s.fx.store_dir()), s.new);
    s.records_agree(Which::New, "nothing and nothing");
    // And if the staged folder was changed too, it is not installed on a guess.
    let s = update_scenario();
    s.kill_at("after_old_aside");
    let dir = swap_dirs(&s.fx).into_iter().find(|d| d.join("journal.json").exists()).unwrap();
    fs::remove_dir_all(dir.join(NAME)).unwrap();
    let copy = fs::read_dir(s.fx.data.join("staging")).unwrap().flatten().map(|e| e.path()).find(|p| p.to_string_lossy().ends_with("-copy")).unwrap();
    fs::write(copy.join(NAME).join("SKILL.md"), b"changed").unwrap();
    let r = s.recover();
    assert_eq!((r.swaps_failed, r.swaps_completed), (1, 0));
    assert!(!s.fx.store_dir().exists(), "nothing was put in on a guess");
}

#[test]
fn a_journal_with_any_one_path_it_could_not_have_made_moves_nothing() {
    // Each of the three paths on its own, so a check on one cannot be carried by a check on another. The state is the one a rollback
    // would act on: the store path empty and the old folder in its backup.
    for field in ["store", "backup", "incoming"] {
        let s = update_scenario();
        s.kill_at("after_old_aside");
        let dir = swap_dirs(&s.fx).into_iter().find(|d| d.join("journal.json").exists()).unwrap();
        let mut journal = read_journal(&dir).unwrap();
        let elsewhere = s.fx.home.join("elsewhere").join("target").join(NAME);
        // The place exists, so a rename aimed at it would succeed: only the check can refuse it.
        fs::create_dir_all(elsewhere.parent().unwrap()).unwrap();
        let aimed = elsewhere.to_string_lossy().into_owned();
        match field {
            "store" => journal.store = aimed,
            "backup" => journal.backup = aimed,
            _ => journal.incoming = aimed,
        }
        fs::write(dir.join("journal.json"), serde_json::to_vec(&journal).unwrap()).unwrap();
        let r = s.recover();
        assert_eq!(r.swaps_failed, 1, "{field}");
        assert!(!elsewhere.exists(), "{field}: nothing was moved to the path the journal named");
        assert!(dir.join(NAME).is_dir() && !s.fx.store_dir().exists(), "{field}: the old folder stays where Hanger put it");
    }
}

#[test]
fn a_folder_edited_while_hanger_was_down_is_left_alone_and_marked_failed() {
    // Nothing had moved, but what is at the store path is no longer the folder the journal fingerprinted: Hanger does not call it
    // the old skill.
    let s = update_scenario();
    s.kill_at("after_planned");
    fs::write(s.fx.store_dir().join("SKILL.md"), b"edited while Hanger was not running").unwrap();
    let edited = tree_of(&s.fx.store_dir());
    let r = s.recover();
    assert_eq!((r.swaps_failed, r.swaps_rolled_back), (1, 0));
    assert_eq!(tree_of(&s.fx.store_dir()), edited, "their edit is untouched");
}

#[test]
fn two_killed_swaps_at_once_both_recover_without_interfering() {
    let fx = Fx::new();
    let (_, a_v1) = fx.install_v1();
    let a_old = tree_of(&fx.store_dir());
    let a_v2 = fx.stage_v2();

    // A second skill in the same store and data directory.
    let b_name = "notes-tools";
    let b_folder = "skills/notes-tools";
    let b_v1 = fx.stage(COMMIT_1, &[("SKILL.md", b"---\nname: notes-tools\ndescription: v1\n---\n", "100644")]);
    let mut req_b1 = b_v1.request();
    req_b1.name = b_name;
    req_b1.folder = b_folder;
    let b_done = tauri_app_lib::skill_source::install::install(&fx.places.skills, &fx.data, &req_b1, now()).unwrap();
    let b_store = fx.places.skills.store.join(b_name);
    let b_v2 = fx.stage(COMMIT_2, &[("SKILL.md", b"---\nname: notes-tools\ndescription: v2\n---\n", "100644")]);

    let status_a = run_child(&fx, "update", &a_v1.record_id, Some(&a_v2), "after_old_aside");
    assert_eq!(status_a.signal(), Some(6));

    let mut child_b = Command::new(std::env::current_exe().unwrap());
    child_b
        .args(["--exact", "child_swap_then_abort", "--nocapture", "--test-threads=1"])
        .env("HANGER_TEST_KILL_AT", "after_rename_2")
        .env("HANGER_CHILD_KIND", "update")
        .env("HANGER_CHILD_HOME", &fx.home)
        .env("HANGER_CHILD_DATA", &fx.data)
        .env("HANGER_CHILD_RECORD", &b_done.record_id)
        .env("HANGER_CHILD_NAME", b_name)
        .env("HANGER_CHILD_FOLDER", b_folder)
        .env("HANGER_CHILD_STAGING", &b_v2.staging)
        .env("HANGER_CHILD_COMMIT", &b_v2.commit)
        .env("HANGER_CHILD_TREE", &b_v2.tree_sha)
        .env("HANGER_CHILD_FILES", serde_json::to_string(&b_v2.files).unwrap());
    assert_eq!(child_b.status().unwrap().signal(), Some(6));

    let recovered = at_start(&fx.places.skills, &fx.data, now());
    assert_eq!((recovered.swaps_rolled_back, recovered.swaps_completed, recovered.swaps_failed), (1, 1, 0));
    assert_eq!(tree_of(&fx.store_dir()), a_old, "skill A rolled back to v1");
    assert!(fs::read_to_string(b_store.join("SKILL.md")).unwrap().contains("v2"), "skill B rolled forward to v2");
    let current = records::current_records(&fx.records());
    assert_eq!(current.iter().find(|r| r.name == NAME).unwrap().commit, COMMIT_1);
    assert_eq!(current.iter().find(|r| r.name == b_name).unwrap().commit, COMMIT_2);
}
