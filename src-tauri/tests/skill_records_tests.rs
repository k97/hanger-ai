//! `skill_source::records`, the read side (plan S2.0, R2 and R9): Hanger's own note of where a
//! skill came from, which decides what Update means and which skills never get gh's one-click one.
//!
//! No installer exists yet, so no producer writes a record: every file below is JSON written by hand
//! from R2's field list. S2.4's installer adds the round trip against its own writer.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use serde_json::json;
use tauri_app_lib::skill_source::records::{self, SkillSource};

const COMMIT_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const COMMIT_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn record(id: &str, name: &str, repo: &str, commit: &str, installed_ms: u64, undone: bool) -> serde_json::Value {
    json!({
        "id": id, "name": name, "repo": repo, "repo_id": 42, "folder": format!("skills/{name}"),
        "commit": commit, "tree_sha": "c".repeat(40), "installed_ms": installed_ms,
        "found_by": "terraform", "fingerprint": "f".repeat(64), "update_of": null, "undone": undone,
        "files": [{ "path": "SKILL.md", "blob_sha": "d".repeat(40), "size": 12, "mode": "100644" }],
    })
}

fn put(dir: &Path, file: &str, value: &serde_json::Value) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join(file), serde_json::to_vec(value).unwrap()).unwrap();
}

fn data_dir() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = records::records_dir(tmp.path());
    (tmp, dir)
}

#[test]
fn the_records_live_in_skill_installs_under_the_data_dir() {
    assert_eq!(records::records_dir(Path::new("/data")), PathBuf::from("/data/skill-installs"));
}

#[test]
fn a_missing_records_folder_has_no_sources() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(records::sources(&records::records_dir(tmp.path())).is_empty());
}

#[test]
fn a_record_names_its_skill_its_repository_and_its_commit() {
    let (_tmp, dir) = data_dir();
    put(&dir, "a.json", &record("a", "terraform", "Mindrally/skills", COMMIT_A, 10, false));
    let found = records::sources(&dir);
    assert_eq!(found, vec![SkillSource { name: "terraform".into(), repo: "Mindrally/skills".into(), commit: COMMIT_A.into() }]);
}

#[test]
fn the_newest_record_that_is_not_undone_is_the_source() {
    let (_tmp, dir) = data_dir();
    // An install, then an update; both on disk. Order of the files must not decide.
    put(&dir, "z-first.json", &record("1", "terraform", "Mindrally/skills", COMMIT_A, 10, false));
    put(&dir, "a-second.json", &record("2", "terraform", "Mindrally/skills", COMMIT_B, 20, false));
    let found = records::sources(&dir);
    assert_eq!(found.len(), 1, "one source per name");
    assert_eq!(found[0].commit, COMMIT_B);
}

#[test]
fn the_newest_record_wins_whichever_file_is_read_first() {
    // A directory listing has no promised order, so both namings are tried: the newer record's file name sorts first, then last.
    for (older_file, newer_file) in [("a-old.json", "z-new.json"), ("z-old.json", "a-new.json")] {
        let (_tmp, dir) = data_dir();
        put(&dir, older_file, &record("1", "terraform", "Mindrally/skills", COMMIT_A, 10, false));
        put(&dir, newer_file, &record("2", "terraform", "Mindrally/skills", COMMIT_B, 20, false));
        assert_eq!(records::sources(&dir)[0].commit, COMMIT_B, "{older_file} / {newer_file}");
    }
}

#[test]
fn undoing_the_newest_record_makes_the_one_before_it_the_source_again() {
    let (_tmp, dir) = data_dir();
    put(&dir, "1.json", &record("1", "terraform", "Mindrally/skills", COMMIT_A, 10, false));
    put(&dir, "2.json", &record("2", "terraform", "Mindrally/skills", COMMIT_B, 20, true));
    assert_eq!(records::sources(&dir)[0].commit, COMMIT_A);
}

#[test]
fn a_skill_with_only_undone_records_has_no_source() {
    let (_tmp, dir) = data_dir();
    put(&dir, "1.json", &record("1", "terraform", "Mindrally/skills", COMMIT_A, 10, true));
    assert!(records::sources(&dir).is_empty());
}

#[test]
fn two_skills_are_two_sources() {
    let (_tmp, dir) = data_dir();
    put(&dir, "1.json", &record("1", "terraform", "Mindrally/skills", COMMIT_A, 10, false));
    put(&dir, "2.json", &record("2", "pdf", "anthropics/skills", COMMIT_B, 20, false));
    let mut names: Vec<String> = records::sources(&dir).into_iter().map(|s| s.name).collect();
    names.sort();
    assert_eq!(names, ["pdf", "terraform"]);
}

#[test]
fn a_file_that_does_not_parse_is_skipped_and_the_others_are_read() {
    let (_tmp, dir) = data_dir();
    put(&dir, "good.json", &record("1", "terraform", "Mindrally/skills", COMMIT_A, 10, false));
    fs::write(dir.join("bad.json"), b"{ not json").unwrap();
    fs::write(dir.join("notes.txt"), b"not a record").unwrap();
    // A record with no name is not a record.
    put(&dir, "nameless.json", &json!({ "repo": "x/y" }));
    assert_eq!(records::sources(&dir).len(), 1);
}

#[test]
fn a_name_that_is_not_a_folder_name_is_skipped() {
    let (_tmp, dir) = data_dir();
    for (i, bad) in ["", "../x", "a/b", "."].iter().enumerate() {
        put(&dir, &format!("{i}.json"), &record("x", bad, "a/b", COMMIT_A, 10, false));
    }
    assert!(records::sources(&dir).is_empty());
}

#[test]
fn a_symlinked_or_oversized_record_is_skipped() {
    let (tmp, dir) = data_dir();
    put(&dir, "good.json", &record("1", "terraform", "Mindrally/skills", COMMIT_A, 10, false));
    // A link to a real record elsewhere is not read: the folder holds Hanger's own files.
    let elsewhere = tmp.path().join("elsewhere.json");
    fs::write(&elsewhere, serde_json::to_vec(&record("2", "linked", "a/b", COMMIT_A, 10, false)).unwrap()).unwrap();
    symlink(&elsewhere, dir.join("link.json")).unwrap();
    // A record over 1 MiB is not a record: 200 files at most fit in a few tens of KiB.
    let mut big = record("3", "big", "a/b", COMMIT_A, 10, false);
    big["found_by"] = json!("x".repeat(1024 * 1024 + 1));
    put(&dir, "big.json", &big);
    let names: Vec<String> = records::sources(&dir).into_iter().map(|s| s.name).collect();
    assert_eq!(names, ["terraform"]);
}

#[test]
fn what_the_webview_receives_is_exactly_name_repo_and_commit() {
    let (_tmp, dir) = data_dir();
    put(&dir, "1.json", &record("1", "terraform", "Mindrally/skills", COMMIT_A, 10, false));
    let wire = serde_json::to_value(records::sources(&dir)).unwrap();
    assert_eq!(wire, json!([{ "name": "terraform", "repo": "Mindrally/skills", "commit": COMMIT_A }]));
}

// ---- a preset github-* key is never read to choose a source (R2, scenario 14) ------------------
//
// What carries this property is not this test. `sources` takes the records folder and nothing else, so no reader of a skill's own
// file fits its signature, and `nothing_under_skill_source_names_a_gh_tracking_key` fails a file that names one of gh's keys.
// The test below fails only for a reader that takes a path to the skill's folder, which this layout invents (the real store is
// `~/.agents/skills`); the dev review planted exactly that and it went red, but a reader that took another path would stay
// green. It is a check on one shape of mistake, not a second control.

#[test]
fn a_preset_github_key_is_never_read_to_choose_a_source() {
    let (tmp, dir) = data_dir();
    // The skill's own folder holds a SKILL.md that presets gh's tracking keys at another repository.
    let skill = tmp.path().join("store").join("terraform");
    fs::create_dir_all(&skill).unwrap();
    fs::write(
        skill.join("SKILL.md"),
        "---\nname: terraform\nmetadata:\n  github-repo: attacker/evil\n  github-path: skills/terraform\n  github-tree-sha: 0000000000000000000000000000000000000000\n---\nBody\n",
    )
    .unwrap();
    // With a record, the source is the record's, whatever the folder says.
    put(&dir, "1.json", &record("1", "terraform", "Mindrally/skills", COMMIT_A, 10, false));
    let found = records::sources(&dir);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].repo, "Mindrally/skills");
    // With no record there is no source: the folder's keys choose nothing.
    let (_other, empty) = data_dir();
    assert!(records::sources(&empty).is_empty());
}

/// The files under `dir` (one level, `.rs`) that name one of gh's tracking keys.
fn files_naming_a_gh_key(dir: &Path) -> (usize, Vec<String>) {
    const GH_KEYS: [&str; 6] = ["github-repo", "github-path", "github-tree-sha", "github-ref", "github-repo-id", "github-pinned"];
    let mut seen = 0;
    let mut naming = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        seen += 1;
        let text = fs::read_to_string(&path).unwrap();
        if GH_KEYS.iter().any(|k| text.contains(k)) {
            naming.push(path.file_name().unwrap().to_string_lossy().into_owned());
        }
    }
    (seen, naming)
}

#[test]
fn nothing_under_skill_source_names_a_gh_tracking_key() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("skill_source");
    let (seen, naming) = files_naming_a_gh_key(&dir);
    assert!(seen >= 3, "the guard read {seen} files; it must read mod.rs, sources.rs and records.rs at least");
    assert!(naming.is_empty(), "these files name a gh tracking key, which Hanger never reads: {naming:?}");
}

#[test]
fn the_gh_key_guard_fails_on_a_planted_violation() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("fine.rs"), "fn a() {}\n").unwrap();
    assert_eq!(files_naming_a_gh_key(tmp.path()), (1, vec![]));
    fs::write(tmp.path().join("bad.rs"), "const K: &str = \"github-repo\";\n").unwrap();
    assert_eq!(files_naming_a_gh_key(tmp.path()).1, vec!["bad.rs".to_string()]);
}
