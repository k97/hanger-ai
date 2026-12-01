//! The installer's own steps, one at a time (plan 2026-12-01, S2.4): the order record, move, receipt; what each refusal leaves
//! behind; and what the start-up pass makes of a run that was killed between two of them. The seams are `install_with`'s, as
//! `skill_switch::ops::Seams` is the switch's: a stop returns with no clean-up at all, which is the disk a kill at that step
//! leaves. The kill tests then really abort a child process at that point (re-running this test binary), so a destructor or a
//! lock that cleaned up after an in-process stop cannot hide a half-written state.
//!
//! What an abort is not: it keeps everything already handed to the kernel, so these prove recovery after a crash of Hanger, not
//! after a power cut (plan R7).

mod github_stub;

use std::fs;
use std::os::unix::fs::symlink;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use github_stub::{folder, world, World};
use serde_json::Value;
use tauri_app_lib::mcp::switch::apply::{command_receipts_dir, load_command};
use tauri_app_lib::mcp_server::places::server_places_in;
use tauri_app_lib::mcp_server::proposals::{self, Ask};
use tauri_app_lib::skill_source::install::{install, install_with, InstallError, Request, Seams, Step};
use tauri_app_lib::skill_source::recover::at_start;
use tauri_app_lib::skill_source::records::{self, InstallRecord, RecordFile};
use tauri_app_lib::skill_switch::tree::fingerprint;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

/// A run that searched and filed one install: the world and the proposal's id.
async fn filed() -> (World, String) {
    let mut w = world(folder()).await;
    let id = w.search().await;
    let said: Value = serde_json::from_str(&w.install(&id).await.text).unwrap();
    let proposal = said["result"]["id"].as_str().unwrap().to_string();
    (w, proposal)
}

/// What the proposal says to install, as the installer takes it.
struct Filed {
    repo: String,
    repo_id: u64,
    commit: String,
    folder: String,
    tree_sha: String,
    staging: String,
    name: String,
    files: Vec<tauri_app_lib::skill_source::pin::PinnedFile>,
    found_by: Option<String>,
}

impl Filed {
    fn of(places: &tauri_app_lib::mcp_server::places::ServerPlaces, id: &str) -> Filed {
        match proposals::load(&places.proposals, id, now()).unwrap().ask {
            Ask::InstallSkill { repo, repo_id, commit, folder, tree_sha, staging, name, files, found_by, .. } => {
                Filed { repo, repo_id, commit, folder, tree_sha, staging, name, files, found_by }
            }
            other => panic!("{other:?}"),
        }
    }
    fn request(&self) -> Request<'_> {
        Request {
            repo: &self.repo,
            repo_id: self.repo_id,
            commit: &self.commit,
            folder: &self.folder,
            tree_sha: &self.tree_sha,
            staging: &self.staging,
            name: &self.name,
            files: &self.files,
            found_by: self.found_by.as_deref(),
        }
    }
}

fn store_dir(w: &World) -> PathBuf {
    w.home.join(".agents/skills/pdf-tools")
}

fn record_files(w: &World) -> Vec<InstallRecord> {
    records::list(&records::records_dir(&w.places.data_dir))
}

fn stop(step: Step) -> Seams<'static> {
    Seams { stop_at: Some(step), ..Seams::default() }
}

fn names_under(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(dir).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    out.sort();
    out
}

// ---- what a refusal leaves behind ----------------------------------------------------------------------------------------

#[tokio::test]
async fn the_installer_rehashes_the_staged_bytes_itself_and_a_changed_byte_is_staging_changed() {
    let (w, id) = filed().await;
    let f = Filed::of(&w.places, &id);
    let staged = w.places.data_dir.join("staging").join(&f.staging).join("SKILL.md");
    let mut bytes = fs::read(&staged).unwrap();
    bytes[0] ^= 1;
    fs::write(&staged, bytes).unwrap();
    let refused = install(&w.places.skills, &w.places.data_dir, &f.request(), now()).unwrap_err();
    assert_eq!(refused, InstallError::StagingChanged);
    assert_eq!(refused.code(), "staging_changed");
    assert!(!store_dir(&w).exists() && record_files(&w).is_empty());
    assert!(names_under(&w.places.data_dir.join("staging")).iter().all(|n| !n.ends_with("-copy")), "no half copy left");
}

#[tokio::test]
async fn a_name_that_starts_with_a_dash_or_leaves_the_store_is_refused_before_any_write() {
    let (w, id) = filed().await;
    let f = Filed::of(&w.places, &id);
    for bad in ["-rf", "../x", "a/b", ".hidden", ""] {
        let mut request = f.request();
        request.name = bad;
        let refused = install(&w.places.skills, &w.places.data_dir, &request, now()).unwrap_err();
        assert_eq!(refused, InstallError::NameRefused, "{bad:?}");
    }
    assert!(!w.home.join(".agents").exists() && record_files(&w).is_empty());
}

#[tokio::test]
async fn the_store_folder_is_never_overwritten() {
    let (w, id) = filed().await;
    let f = Filed::of(&w.places, &id);
    let planted = store_dir(&w);
    // Someone makes the folder after the name was checked and before the move.
    let plant = |_: &Path| {
        fs::create_dir_all(&planted).unwrap();
        fs::write(planted.join("SKILL.md"), "theirs\n").unwrap();
    };
    let refused = install_with(&w.places.skills, &w.places.data_dir, &f.request(), now(), &Seams { before_move: &plant, ..Seams::default() }).unwrap_err();
    assert_eq!(refused, InstallError::AlreadyThere);
    assert_eq!(fs::read(planted.join("SKILL.md")).unwrap(), b"theirs\n", "the folder that was there is untouched");
    assert!(!planted.join("scripts").exists(), "nothing of ours went into it");
    assert!(record_files(&w).is_empty(), "no record for a write that did not happen");
    assert!(names_under(&w.places.data_dir.join("staging")).iter().all(|n| !n.ends_with("-copy")), "the copy is cleaned up");
}

/// Review finding 1a: the non-empty folder above is refused by plain `rename` too (ENOTEMPTY), so it could not tell `rename_no_replace`
/// from a rename that maps its error. An EMPTY folder is what a plain `rename` replaces without a word, and a link is what a rename
/// replaces by name: both must be refused, and left as they were.
#[tokio::test]
async fn an_empty_folder_or_a_link_that_appears_before_the_move_is_never_replaced() {
    let (w, id) = filed().await;
    let f = Filed::of(&w.places, &id);
    let slot = store_dir(&w);
    let outside = w.home.join("elsewhere");
    fs::create_dir_all(&outside).unwrap();
    let planted: [(&str, Box<dyn Fn(&Path) + Sync>); 3] = [
        ("an empty folder", Box::new(|p| fs::create_dir_all(p).unwrap())),
        ("a link to a folder", Box::new(|p| symlink(&outside, p).unwrap())),
        ("a dangling link", Box::new(|p| symlink(w.home.join("nothing-here"), p).unwrap())),
    ];
    for (what, plant) in &planted {
        fs::create_dir_all(slot.parent().unwrap()).unwrap();
        let put = |p: &Path| plant(p);
        let refused = install_with(&w.places.skills, &w.places.data_dir, &f.request(), now(), &Seams { before_move: &put, ..Seams::default() }).unwrap_err();
        assert_eq!(refused, InstallError::AlreadyThere, "{what}");
        let meta = fs::symlink_metadata(&slot).unwrap_or_else(|_| panic!("{what}: the planted entry is gone"));
        if what.contains("link") {
            assert!(meta.file_type().is_symlink(), "{what}: replaced by a folder");
            assert!(fs::read_dir(&outside).unwrap().next().is_none(), "{what}: written through the link");
        } else {
            assert!(meta.is_dir() && fs::read_dir(&slot).unwrap().next().is_none(), "{what}: not left empty");
        }
        assert!(record_files(&w).is_empty(), "{what}: a record for a write that did not happen");
        fs::remove_file(&slot).or_else(|_| fs::remove_dir(&slot)).unwrap();
    }
}

#[tokio::test]
async fn a_taken_name_never_reaches_the_move() {
    // "Before any write": the name is checked first, so the point just before the move is never reached and no record was made.
    let (w, id) = filed().await;
    let f = Filed::of(&w.places, &id);
    fs::create_dir_all(store_dir(&w)).unwrap();
    let reached = std::sync::atomic::AtomicBool::new(false);
    let note = |_: &Path| reached.store(true, std::sync::atomic::Ordering::SeqCst);
    let refused = install_with(&w.places.skills, &w.places.data_dir, &f.request(), now(), &Seams { before_move: &note, ..Seams::default() }).unwrap_err();
    assert_eq!(refused, InstallError::AlreadyThere);
    assert!(!reached.load(std::sync::atomic::Ordering::SeqCst), "a copy was made and a record written for a name that was taken");
    assert!(names_under(&w.places.data_dir.join("staging")).iter().all(|n| !n.ends_with("-copy")));
}

#[tokio::test]
async fn the_record_is_written_before_the_move_and_removed_if_the_move_fails() {
    let (w, id) = filed().await;
    let f = Filed::of(&w.places, &id);
    let seen = std::sync::Mutex::new((usize::MAX, true));
    let observe = |_: &Path| {
        // At the point just before the move: the record is on disk and the folder is not in the store.
        *seen.lock().unwrap() = (record_files(&w).len(), store_dir(&w).exists());
        fs::create_dir_all(store_dir(&w)).unwrap(); // and make the move fail
    };
    let refused = install_with(&w.places.skills, &w.places.data_dir, &f.request(), now(), &Seams { before_move: &observe, ..Seams::default() }).unwrap_err();
    assert_eq!(refused, InstallError::AlreadyThere);
    assert_eq!(*seen.lock().unwrap(), (1, false), "one record, no folder yet, when the move was about to run");
    assert!(record_files(&w).is_empty(), "removed again once the move failed");
}

#[tokio::test]
async fn cross_volume_is_refused_before_anything_is_written() {
    let (w, id) = filed().await;
    let f = Filed::of(&w.places, &id);
    // The store and Hanger's data are on different volumes: a rename could not cross, and Hanger does not copy instead.
    let volume = |p: &Path| Ok(if p.starts_with(&w.places.data_dir) { 1 } else { 2 });
    let refused = install_with(&w.places.skills, &w.places.data_dir, &f.request(), now(), &Seams { volume: &volume, ..Seams::default() }).unwrap_err();
    assert_eq!(refused, InstallError::CrossVolume);
    assert_eq!(refused.code(), "cross_volume");
    assert!(!w.home.join(".agents").exists() && record_files(&w).is_empty());
    assert!(names_under(&w.places.data_dir.join("staging")).iter().all(|n| !n.ends_with("-copy")));
}

// ---- the record, written and read back ---------------------------------------------------------------------------------------

#[tokio::test]
async fn a_record_the_installer_wrote_is_read_back_by_the_readers() {
    let (w, id) = filed().await;
    let f = Filed::of(&w.places, &id);
    let done = install(&w.places.skills, &w.places.data_dir, &f.request(), now()).unwrap();
    let dir = records::records_dir(&w.places.data_dir);
    let record = records::load(&dir, &done.record_id).expect("loads by its id");
    assert_eq!(record.repo_id, f.repo_id);
    assert_eq!(record.tree_sha, f.tree_sha);
    assert_eq!(record.files, f.files.iter().map(|p| RecordFile { path: p.path.clone(), blob_sha: p.blob_sha.clone(), size: p.size, mode: p.mode.clone() }).collect::<Vec<_>>());
    assert_eq!(records::list(&dir), vec![record.clone()]);
    let sources = records::sources(&dir);
    assert_eq!((sources[0].name.as_str(), sources[0].repo.as_str(), sources[0].commit.as_str()), ("pdf-tools", f.repo.as_str(), f.commit.as_str()));
    let mode = std::os::unix::fs::PermissionsExt::mode(&fs::metadata(dir.join(format!("{}.json", record.id))).unwrap().permissions()) & 0o777;
    assert_eq!(mode, 0o600, "a record is Hanger's own");
    assert!(names_under(&dir).iter().all(|n| n.ends_with(".json")), "no temp file left: {:?}", names_under(&dir));
}

// ---- killed between two steps ----------------------------------------------------------------------------------------------

/// The child of the kill tests: this test binary run again with the step in its environment. It installs, stopping at the step
/// with no clean-up, and aborts at once. Run on its own it does nothing.
#[test]
fn child_install_then_abort() {
    let Ok(step) = std::env::var("HANGER_CHILD_STEP") else { return };
    let (home, data, id) = (std::env::var("HANGER_CHILD_HOME").unwrap(), std::env::var("HANGER_CHILD_DATA").unwrap(), std::env::var("HANGER_CHILD_ID").unwrap());
    let places = server_places_in(Path::new(&home), Path::new("/"), Path::new(&data));
    let f = Filed::of(&places, &id);
    let step = match step.as_str() {
        "after_copy" => Step::AfterCopy,
        "after_record" => Step::AfterRecord,
        "after_move" => Step::AfterMove,
        other => panic!("{other}"),
    };
    let _ = install_with(&places.skills, &places.data_dir, &f.request(), now(), &stop(step));
    std::process::abort();
}

/// Runs the install in a child that aborts at `step`; the signal proves it was killed and not returned.
fn killed_at(w: &World, id: &str, step: &str) {
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_install_then_abort", "--nocapture", "--test-threads=1"])
        .env("HANGER_CHILD_STEP", step)
        .env("HANGER_CHILD_HOME", &w.home)
        .env("HANGER_CHILD_DATA", &w.places.data_dir)
        .env("HANGER_CHILD_ID", id)
        .status()
        .unwrap();
    assert_eq!(status.signal(), Some(6), "the child was aborted at {step}: {status:?}");
}

#[tokio::test]
async fn a_kill_after_the_copy_leaves_the_store_alone_and_the_copy_is_swept() {
    let (w, id) = filed().await;
    killed_at(&w, &id, "after_copy");
    assert!(!store_dir(&w).exists() && record_files(&w).is_empty(), "nothing was written to the store or recorded");
    let copies = |w: &World| names_under(&w.places.data_dir.join("staging")).into_iter().filter(|n| n.ends_with("-copy")).collect::<Vec<_>>();
    assert_eq!(copies(&w).len(), 1, "the half-made copy is on disk");
    at_start(&w.places.skills, &w.places.data_dir, now());
    assert_eq!(copies(&w).len(), 1, "a copy from this hour is not swept");
    at_start(&w.places.skills, &w.places.data_dir, now() + 2 * DAY_MS);
    assert!(copies(&w).is_empty());
}

#[tokio::test]
async fn a_record_with_no_folder_and_no_receipt_is_discarded_at_start() {
    let (w, id) = filed().await;
    killed_at(&w, &id, "after_record");
    assert_eq!(record_files(&w).len(), 1, "the record was written before the move");
    assert!(!store_dir(&w).exists());
    let did = at_start(&w.places.skills, &w.places.data_dir, now());
    assert_eq!(did.discarded, 1);
    assert!(record_files(&w).is_empty(), "provenance for a skill that is not there is not kept");
    assert!(!store_dir(&w).exists(), "and nothing was installed by the recovery");
    assert_eq!(at_start(&w.places.skills, &w.places.data_dir, now()).discarded, 0, "once only");
}

#[tokio::test]
async fn a_kill_between_the_move_and_the_receipt_is_completed_at_start() {
    let (w, id) = filed().await;
    killed_at(&w, &id, "after_move");
    let record = record_files(&w).remove(0);
    assert!(store_dir(&w).join("SKILL.md").is_file(), "the folder is in the store");
    let receipt_id = format!("cmd:{}", record.id);
    let receipts = command_receipts_dir(&w.places.data_dir);
    assert!(load_command(&receipts, &receipt_id).is_none(), "but it has no receipt, so no Undo");
    let did = at_start(&w.places.skills, &w.places.data_dir, now());
    assert_eq!(did.completed, 1);
    let receipt = load_command(&receipts, &receipt_id).expect("the receipt is written now");
    assert_eq!(serde_json::to_value(receipt.program).unwrap(), "skill_install");
    assert_eq!(receipt.reverse_args, vec![format!("install:{}", record.id)]);
    assert_eq!(receipt.what, "skill · install · pdf-tools");
    assert_eq!(record_files(&w), vec![record], "the record is as it was");
    assert_eq!(at_start(&w.places.skills, &w.places.data_dir, now()).completed, 0, "once only");
}

#[tokio::test]
async fn a_record_whose_folder_changed_before_recovery_is_left_alone_and_gets_no_receipt() {
    let (w, id) = filed().await;
    killed_at(&w, &id, "after_move");
    // The person edited the skill before Hanger started again: Hanger cannot say this folder is what the record wrote.
    fs::write(store_dir(&w).join("SKILL.md"), "edited\n").unwrap();
    let record = record_files(&w).remove(0);
    let did = at_start(&w.places.skills, &w.places.data_dir, now());
    assert_eq!((did.completed, did.discarded), (0, 0));
    assert!(load_command(&command_receipts_dir(&w.places.data_dir), &format!("cmd:{}", record.id)).is_none());
    assert_eq!(record_files(&w), vec![record], "nothing was guessed");
    assert_eq!(fs::read(store_dir(&w).join("SKILL.md")).unwrap(), b"edited\n");
}

/// Review finding 1b: recovery never deletes a folder it did not make. A folder in the store that no record names is the person's
/// own (or another tool's), and the start-up pass, which runs on every launch, must leave it exactly as it was.
#[tokio::test]
async fn a_store_folder_no_record_names_survives_the_start_up_pass() {
    let (w, _id) = filed().await;
    let own = w.home.join(".agents/skills/my-own-skill");
    fs::create_dir_all(own.join("notes")).unwrap();
    fs::write(own.join("SKILL.md"), "mine\n").unwrap();
    fs::write(own.join("notes/a.txt"), "a\n").unwrap();
    let fp = fingerprint(&own).unwrap();
    // No record names it, so recovery has nothing to complete or discard for it.
    let did = at_start(&w.places.skills, &w.places.data_dir, now() + 2 * DAY_MS);
    assert_eq!((did.completed, did.discarded), (0, 0));
    assert_eq!(fingerprint(&own).unwrap(), fp, "the person's skill is as it was");
    assert!(own.join("notes/a.txt").is_file());
}

/// Review finding 1c: the same for the folder of a FINISHED install (its receipt is there) that the person has since edited.
/// Recovery has nothing to say about it; an edit is not a reason to touch it.
#[tokio::test]
async fn a_finished_installs_edited_folder_survives_the_start_up_pass() {
    let (w, id) = filed().await;
    let f = Filed::of(&w.places, &id);
    let done = install(&w.places.skills, &w.places.data_dir, &f.request(), now()).unwrap();
    fs::write(store_dir(&w).join("SKILL.md"), "edited by the person\n").unwrap();
    fs::write(store_dir(&w).join("extra.txt"), "theirs\n").unwrap();
    let fp = fingerprint(&store_dir(&w)).unwrap();
    let record = record_files(&w).remove(0);
    let did = at_start(&w.places.skills, &w.places.data_dir, now() + 2 * DAY_MS);
    assert_eq!((did.completed, did.discarded, did.rolled_back, did.finished), (0, 0, 0, 0));
    assert_eq!(fingerprint(&store_dir(&w)).unwrap(), fp, "the edited folder is as the person left it");
    assert_eq!(fs::read(store_dir(&w).join("extra.txt")).unwrap(), b"theirs\n");
    assert_eq!(record_files(&w), vec![record], "and its record and receipt are untouched");
    assert!(load_command(&command_receipts_dir(&w.places.data_dir), done.receipt_id.as_deref().unwrap()).is_some());
}

#[tokio::test]
async fn a_finished_install_is_not_touched_by_the_start_up_pass() {
    let (w, id) = filed().await;
    let f = Filed::of(&w.places, &id);
    let done = install(&w.places.skills, &w.places.data_dir, &f.request(), now()).unwrap();
    assert!(load_command(&command_receipts_dir(&w.places.data_dir), done.receipt_id.as_deref().unwrap()).is_some());
    let fp = fingerprint(&store_dir(&w)).unwrap();
    let did = at_start(&w.places.skills, &w.places.data_dir, now() + 2 * DAY_MS);
    assert_eq!((did.completed, did.discarded), (0, 0));
    assert_eq!(fingerprint(&store_dir(&w)).unwrap(), fp);
    assert_eq!(record_files(&w).len(), 1);
}

// ---- the staging sweep ----------------------------------------------------------------------------------------------------

#[tokio::test]
async fn a_staging_folder_from_a_killed_run_is_swept() {
    let (w, id) = filed().await;
    let f = Filed::of(&w.places, &id);
    let staging = w.places.data_dir.join("staging");
    assert_eq!(names_under(&staging), vec![f.staging.clone()]);
    assert_eq!(at_start(&w.places.skills, &w.places.data_dir, now()).swept, 0, "yesterday's, not this hour's");
    assert_eq!(names_under(&staging).len(), 1);
    assert_eq!(at_start(&w.places.skills, &w.places.data_dir, now() + 2 * DAY_MS).swept, 1);
    assert!(names_under(&staging).is_empty());
}

#[tokio::test]
async fn the_sweep_removes_a_link_in_the_staging_area_and_not_what_it_points_at() {
    let (w, _id) = filed().await;
    let outside = w.home.join("precious");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("keep.txt"), "keep\n").unwrap();
    symlink(&outside, w.places.data_dir.join("staging").join("evil")).unwrap();
    at_start(&w.places.skills, &w.places.data_dir, now() + 2 * DAY_MS);
    assert_eq!(fs::read(outside.join("keep.txt")).unwrap(), b"keep\n", "the target of a planted link is not swept");
    assert!(!w.places.data_dir.join("staging").join("evil").exists());
}

#[test]
fn a_missing_data_folder_is_nothing_to_recover() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let data = tmp.path().join("data");
    let places = server_places_in(&home, Path::new("/"), &data);
    let did = at_start(&places.skills, &data, now());
    assert_eq!((did.completed, did.discarded, did.swept), (0, 0, 0));
    assert!(!data.exists(), "a pass over nothing makes nothing");
}

// ---- no staged or installed name is handed to a program ---------------------------------------------------------------------

/// The files under `dir` that start a program. S2a review: `component_ok` allows a leading `-`, which is safe only while every
/// write is a Rust `fs` call, so nothing under `skill_source` may start one.
fn files_that_start_a_program(dir: &Path) -> (usize, Vec<String>) {
    const WAYS: [&str; 5] = ["Command::new", "run_capture", "std::process", "tokio::process", "xdg-open"];
    let (mut read, mut found) = (0, Vec::new());
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        // `sources.rs` is the search adapter: it runs `gh` with the person's own words, and no installed or staged name.
        if path.extension().is_some_and(|e| e == "rs") && path.file_name().is_some_and(|n| n != "sources.rs") {
            read += 1;
            let text = fs::read_to_string(&path).unwrap();
            for way in WAYS.iter().filter(|w| text.contains(**w)) {
                found.push(format!("{} names `{way}`", path.display()));
            }
        }
    }
    (read, found)
}

#[test]
fn nothing_under_skill_source_starts_a_program() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/skill_source");
    let (read, found) = files_that_start_a_program(&dir);
    assert!(read >= 7, "the guard read {read} files");
    assert!(found.is_empty(), "a staged or installed name could reach a command: {found:?}");
    assert!(dir.join("install.rs").is_file() && dir.join("recover.rs").is_file(), "the installer and the recovery pass are where the guard looks");
}

/// The approval path has no way to ask GitHub: none of these files names the fetcher, an HTTP client or the API. Approval is
/// `approve.rs` calling `install`, which reads the staging folder and writes the store.
fn files_that_can_fetch(files: &[PathBuf]) -> Vec<String> {
    const WAYS: [&str; 5] = ["Fetcher", "reqwest", "api_json", "raw_file", "fetch::stage"];
    let mut found = Vec::new();
    for file in files {
        let text = fs::read_to_string(file).unwrap();
        found.extend(WAYS.iter().filter(|w| text.contains(**w)).map(|w| format!("{} names `{w}`", file.display())));
    }
    found
}

#[test]
fn nothing_that_approves_an_install_can_fetch() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    // `approve.rs` also builds a Registry fetch for adding a server, so only the install's own functions are read from it.
    let approve = fs::read_to_string(src.join("mcp_server/approve.rs")).unwrap();
    let start = approve.find("fn install_skill(").expect("approve.rs holds install_skill");
    let body = &approve[start..start + approve[start..].find("\n}\n").unwrap()];
    assert!(!["Fetcher", "reqwest", "api_json", "fetch::stage", ".await"].iter().any(|w| body.contains(w)), "install_skill can fetch: {body}");
    let files: Vec<PathBuf> = ["install.rs", "recover.rs", "records.rs", "view.rs"].iter().map(|f| src.join("skill_source").join(f)).collect();
    assert_eq!(files_that_can_fetch(&files), Vec::<String>::new());
}

#[test]
fn the_fetch_guard_fails_on_a_planted_violation() {
    let tmp = tempfile::tempdir().unwrap();
    let fine = tmp.path().join("fine.rs");
    fs::write(&fine, "fn a() {}\n").unwrap();
    assert!(files_that_can_fetch(&[fine.clone()]).is_empty());
    let bad = tmp.path().join("bad.rs");
    fs::write(&bad, "use super::fetch::Fetcher;\n").unwrap();
    assert!(!files_that_can_fetch(&[fine, bad]).is_empty());
}

#[test]
fn the_program_guard_fails_on_a_planted_violation() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("fine.rs"), "fn a() {}\n").unwrap();
    assert!(files_that_start_a_program(tmp.path()).1.is_empty());
    fs::write(tmp.path().join("bad.rs"), "fn a() { std::process::Command::new(\"open\"); }\n").unwrap();
    assert!(!files_that_start_a_program(tmp.path()).1.is_empty());
}
