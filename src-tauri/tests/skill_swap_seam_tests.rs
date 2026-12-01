//! The kill seam (plan 2026-12-01, R7 and section 8 risks): `HANGER_TEST_KILL_AT` stops Hanger in the middle of a swap so a test can
//! see what a kill leaves. It must not exist in a release build, so it is read in one item that only a debug build compiles, and the
//! names the swap fires are the names the fault-injection loop walks. Text guards, in the style of the provider mock's pin
//! (`agent_run_tests.rs`): a release build is not compiled here, so the proof of that is `cargo check --release` (the report says so).

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use tauri_app_lib::skill_source::swap::{JOURNAL_WRITES, KILL_POINTS};

/// Every line of `src/` that names `name`, outside comments, with the item it sits in: the lines of that item's header (attributes
/// and signature, up to its opening brace) joined.
fn items_naming(name: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for entry in walkdir::WalkDir::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).into_iter().map(Result::unwrap) {
        if !entry.file_type().is_file() || entry.path().extension().map_or(true, |e| e != "rs") {
            continue;
        }
        let lines: Vec<String> = fs::read_to_string(entry.path()).unwrap().lines().map(str::to_string).collect();
        for (i, line) in lines.iter().enumerate() {
            if !line.contains(name) || line.trim_start().starts_with("//") {
                continue;
            }
            let fn_at = (0..=i).rev().find(|&j| lines[j].trim_start().starts_with("fn ") || lines[j].contains(" fn ")).expect("not inside a function");
            let mut top = fn_at;
            while top > 0 && (lines[top - 1].trim_start().starts_with("#[") || lines[top - 1].trim_start().starts_with("//")) {
                top -= 1;
            }
            found.push((entry.path().display().to_string(), lines[top..=fn_at].join("\n")));
        }
    }
    found
}

fn is_debug_only(header: &str) -> bool {
    header.lines().any(|l| l.trim() == "#[cfg(debug_assertions)]")
}

#[test]
fn the_kill_variable_is_named_once_and_only_in_a_debug_build_item() {
    let name = "HANGER_TEST_KILL_AT";
    let found = items_naming(name);
    assert_eq!(found.len(), 1, "the variable must be read in one place: {found:?}");
    let (file, header) = &found[0];
    assert!(file.ends_with("kill_seam.rs"), "{file}");
    assert!(is_debug_only(header), "the item that reads {name} is not debug-only:\n{header}");
    // The check can fail: the same item with no attribute, behind `not(...)`, or behind another cfg is refused.
    for planted in ["fn kill() {", "#[cfg(not(debug_assertions))]\nfn kill() {", "#[cfg(test)]\nfn kill() {", "#[cfg(feature = \"x\")]\nfn kill() {"] {
        assert!(!is_debug_only(planted), "{planted}");
    }
    assert!(is_debug_only("#[cfg(debug_assertions)]\npub(crate) fn kill() {"));
}

#[test]
fn a_release_build_has_a_kill_that_does_nothing() {
    let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/kill_seam.rs")).unwrap();
    let release = text.split("#[cfg(not(debug_assertions))]").nth(1).expect("an item for release builds");
    let body = release.lines().find(|l| l.contains("fn kill")).expect("the release `kill`");
    assert!(body.trim().ends_with("{}"), "the release `kill` is not empty: {body}");
    assert!(!release.contains("abort") && !release.contains("env::var"), "the release item reads the environment or aborts");
}

/// The loop in `skill_swap_recovery_tests` walks `KILL_POINTS` and `JOURNAL_WRITES`: a point the swap fires that neither lists would
/// never be killed at. Every literal handed to `kill(..)` in the swap is in the list, and every journal write names a listed step.
#[test]
fn every_point_the_swap_fires_is_in_the_list_the_loop_walks() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/skill_source/swap.rs");
    let text = fs::read_to_string(src).unwrap();
    let fired: BTreeSet<String> = regex::Regex::new(r#"kill\("([a-z_0-9]+)"\)"#).unwrap().captures_iter(&text).map(|c| c[1].to_string()).collect();
    assert!(fired.len() >= 8, "the guard saw {fired:?}");
    let listed: BTreeSet<String> = KILL_POINTS.iter().map(|s| s.to_string()).collect();
    assert_eq!(fired, listed, "the points the swap fires and KILL_POINTS differ");
    let written: BTreeSet<String> = regex::Regex::new(r#"write_journal\([^;]*?"([a-z_]+)"\)"#).unwrap().captures_iter(&text).map(|c| c[1].to_string()).collect();
    let steps: BTreeSet<String> = JOURNAL_WRITES.iter().map(|s| s.to_string()).chain(["recover".to_string()]).collect();
    assert_eq!(written, steps, "the journal writes and JOURNAL_WRITES differ");
    // And the four points inside a journal write are all fired.
    for j in ["j1", "j2", "j3", "j4"] {
        assert!(text.contains(&format!("\".{j}\"")), "{j} is never fired");
    }
}

#[test]
fn the_point_guard_fails_on_a_point_that_is_not_listed() {
    let planted = r#"kill("after_something_new");"#;
    let fired: BTreeSet<String> = regex::Regex::new(r#"kill\("([a-z_0-9]+)"\)"#).unwrap().captures_iter(planted).map(|c| c[1].to_string()).collect();
    assert!(!KILL_POINTS.contains(&fired.iter().next().unwrap().as_str()));
}

/// The journal write's order, pinned by text because an fsync cannot be observed from a test (a process abort keeps the page cache, and a
/// power cut cannot be made in CI; plan R7 and section 11 say so). The file is synced before it is renamed over `journal.json`, and the
/// folder after, and the rename is not made until the whole file is written. A name-and-order tripwire: it proves the calls are there in
/// that order, not that the disk obeyed. It is text, and says so: what makes it fail is `sync_all()`, `fs::rename(&temp`, `keep::sync_folder(dir)`
/// or `write_all(&bytes[half..])` going missing or out of order (reordering the sync and the rename is the case it is for). What it
/// cannot see is a call that is still there and does nothing, or one commented out with its name kept (S2b re-check, finding 5).
#[test]
fn the_journal_write_syncs_the_file_before_it_renames_and_the_folder_after() {
    let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/skill_source/swap.rs")).unwrap();
    let body = text.split("fn write_journal(").nth(1).expect("write_journal").split("\n}\n").next().unwrap();
    let at = |needle: &str| body.find(needle).unwrap_or_else(|| panic!("write_journal no longer holds `{needle}`"));
    let (second_half, sync_file, rename, sync_folder) = (at("write_all(&bytes[half..])"), at("sync_all()"), at("fs::rename(&temp"), at("keep::sync_folder(dir)"));
    assert!(second_half < sync_file && sync_file < rename && rename < sync_folder, "the order is write, sync the file, rename, sync the folder");
}
