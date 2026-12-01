//! `propose_skill_update` (plan 2026-12-01, S2b.2, 4.4 "Update"): the person's own Update button files an install with `update_of`
//! set, pinned to the repository's current commit. It is the person's command and never the Agent's: no host tool files an update,
//! and the Agent's code names nothing that does. A GitHub stub on 127.0.0.1 serves the second version; no test reaches the network.

mod github_stub;
mod swap_support;

use std::fs;
use std::path::{Path, PathBuf};

use github_stub::{blob_sha, Reply, Stub};
use serde_json::json;
use swap_support::*;
use tauri_app_lib::mcp_server::approve::{self, PreviewTarget};
use tauri_app_lib::mcp_server::proposals::{self, Ask, Proposal, ReadTool, Status, PERSON_ASKER};
use tauri_app_lib::skill_source::records;
use tauri_app_lib::skill_source::update::{propose, Outcome};
use tauri_app_lib::skill_switch::ops::switch_off;

/// The folder at `head`, as GitHub would answer for `REPO`: the repository (with `repo_id`), `commits/HEAD`, the folder's tree and its
/// raw files. `tree` is the folder's own tree sha.
fn serve(head: &'static str, tree: String, repo_id: u64, files: Vec<(&'static str, Vec<u8>, &'static str)>) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    let entries: Vec<serde_json::Value> =
        files.iter().map(|(path, bytes, mode)| json!({ "path": path, "mode": mode, "type": "blob", "sha": blob_sha(bytes), "size": bytes.len() })).collect();
    let listing = json!({ "sha": tree, "tree": entries, "truncated": false }).to_string();
    move |target: &str| {
        let path = target.split('?').next().unwrap_or("");
        if path == format!("/api/repos/{REPO}") {
            return Reply::Json(200, json!({ "id": repo_id, "full_name": REPO, "default_branch": "main", "archived": false, "fork": false, "visibility": "public" }).to_string());
        }
        if path == format!("/api/repos/{REPO}/commits/HEAD") {
            return Reply::Json(200, json!({ "sha": head }).to_string());
        }
        if path == format!("/api/repos/{REPO}/git/trees/{head}:{FOLDER}") {
            return Reply::Json(200, listing.clone());
        }
        match files.iter().find(|(p, ..)| path == format!("/raw/{REPO}/{head}/{FOLDER}/{p}")) {
            Some((_, bytes, _)) => Reply::Bytes(bytes.clone()),
            None => Reply::Status(404),
        }
    }
}

fn v2_files() -> Vec<(&'static str, Vec<u8>, &'static str)> {
    vec![("SKILL.md", SKILL_V2.as_bytes().to_vec(), "100644"), ("scripts/run.sh", SCRIPT.to_vec(), "100755"), ("notes.md", b"Some notes.\n".to_vec(), "100644")]
}

fn v1_files() -> Vec<(&'static str, Vec<u8>, &'static str)> {
    vec![("SKILL.md", SKILL_V1.as_bytes().to_vec(), "100644"), ("scripts/run.sh", SCRIPT.to_vec(), "100755")]
}

/// The tree sha `Fx::stage_v1` recorded.
fn tree_1() -> String {
    blob_sha(COMMIT_1.as_bytes())
}

fn tree_2() -> String {
    blob_sha(COMMIT_2.as_bytes())
}

fn targets(stub: &Stub) -> Vec<String> {
    stub.targets.lock().unwrap().clone()
}

fn filed_updates(fx: &Fx) -> Vec<Proposal> {
    proposals::waiting(&fx.places.proposals, now())
}

#[tokio::test]
async fn an_unchanged_commit_files_nothing_and_says_up_to_date() {
    let fx = Fx::new();
    fx.install_v1();
    let staged_before = fs::read_dir(fx.data.join("staging")).map(|d| d.count()).unwrap_or(0);
    let stub = Stub::start(serve(COMMIT_1, tree_1(), 1234, v1_files())).await;
    let said = propose(&fx.places, &stub.fetcher(), NAME, now()).await;
    assert!(matches!(said, Ok(Outcome::UpToDate)), "{said:?}");
    assert!(filed_updates(&fx).is_empty(), "nothing was filed");
    let seen = targets(&stub);
    assert!(seen.iter().all(|t| !t.contains("/git/trees/") && !t.contains("/raw/")), "no folder or file was asked for: {seen:?}");
    assert_eq!(fs::read_dir(fx.data.join("staging")).map(|d| d.count()).unwrap_or(0), staged_before, "nothing was staged");
}

#[tokio::test]
async fn a_newer_commit_with_the_same_folder_is_up_to_date_and_fetches_no_file() {
    let fx = Fx::new();
    fx.install_v1();
    // HEAD moved, the skill's own folder did not: its tree sha is the one on the record.
    let stub = Stub::start(serve(COMMIT_2, tree_1(), 1234, v1_files())).await;
    let said = propose(&fx.places, &stub.fetcher(), NAME, now()).await;
    assert!(matches!(said, Ok(Outcome::UpToDate)), "{said:?}");
    assert!(filed_updates(&fx).is_empty());
    assert!(targets(&stub).iter().all(|t| !t.contains("/raw/")), "{:?}", targets(&stub));
}

#[tokio::test]
async fn a_newer_commit_files_an_install_with_update_of() {
    let fx = Fx::new();
    let (_, installed) = fx.install_v1();
    let stub = Stub::start(serve(COMMIT_2, tree_2(), 1234, v2_files())).await;
    let id = match propose(&fx.places, &stub.fetcher(), NAME, now()).await {
        Ok(Outcome::Filed { proposal_id }) => proposal_id,
        other => panic!("{other:?}"),
    };
    let found = proposals::load(&fx.places.proposals, &id, now()).expect("it is in the queue");
    assert_eq!(found.status, Status::Waiting);
    assert_eq!(found.asked_by.as_deref(), Some(PERSON_ASKER), "the person's own filing");
    let Ask::InstallSkill { repo, repo_id, commit, folder, tree_sha, staging, name, files, update_of, .. } = found.ask else { panic!("not an install") };
    assert_eq!((repo.as_str(), repo_id, commit.as_str(), folder.as_str(), name.as_str()), (REPO, 1234, COMMIT_2, FOLDER, NAME));
    assert_eq!(tree_sha, tree_2());
    assert_eq!(update_of.as_deref(), Some(installed.record_id.as_str()), "it names the install it replaces");
    assert_eq!(files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), ["SKILL.md", "notes.md", "scripts/run.sh"]);
    assert!(fx.data.join("staging").join(&staging).is_dir(), "the bytes are staged for the card");
    // The store is untouched until the person approves.
    assert_eq!(fs::read_to_string(fx.store_dir().join("SKILL.md")).unwrap(), SKILL_V1);
}

#[tokio::test]
async fn a_name_with_no_record_is_refused_and_asks_github_nothing() {
    let fx = Fx::new();
    fs::create_dir_all(fx.store_dir()).unwrap();
    fs::write(fx.store_dir().join("SKILL.md"), b"by hand").unwrap();
    let stub = Stub::start(serve(COMMIT_2, tree_2(), 1234, v2_files())).await;
    assert_eq!(propose(&fx.places, &stub.fetcher(), NAME, now()).await.unwrap_err(), "no_record");
    assert_eq!(propose(&fx.places, &stub.fetcher(), "../x", now()).await.unwrap_err(), "no_record");
    assert_eq!(stub.requests(), 0);
    assert!(filed_updates(&fx).is_empty());
}

#[tokio::test]
async fn a_skill_in_the_keep_is_not_in_store_and_asks_github_nothing() {
    let fx = Fx::new();
    fx.install_v1();
    switch_off(&fx.places.skills, &[], NAME).unwrap();
    let stub = Stub::start(serve(COMMIT_2, tree_2(), 1234, v2_files())).await;
    assert_eq!(propose(&fx.places, &stub.fetcher(), NAME, now()).await.unwrap_err(), "not_in_store");
    assert_eq!(stub.requests(), 0);
}

#[tokio::test]
async fn a_repository_that_answers_with_another_id_is_repo_moved() {
    // The name was deleted and made again by someone else: same `owner/name`, a different repository.
    let fx = Fx::new();
    fx.install_v1();
    let stub = Stub::start(serve(COMMIT_2, tree_2(), 9999, v2_files())).await;
    assert_eq!(propose(&fx.places, &stub.fetcher(), NAME, now()).await.unwrap_err(), "repo_moved");
    assert!(filed_updates(&fx).is_empty());
    assert!(targets(&stub).iter().all(|t| !t.contains("/raw/") && !t.contains("/git/trees/")), "{:?}", targets(&stub));
}

#[tokio::test]
async fn a_full_queue_files_nothing_and_asks_github_nothing() {
    let fx = Fx::new();
    fx.install_v1();
    for i in 0..proposals::MAX_WAITING {
        let p = Proposal {
            id: format!("00000000-0000-4000-8000-00000000000{i}"),
            at_ms: now(),
            asked_by: None,
            ask: Ask::Read { tool: ReadTool::Reach, id: format!("x{i}") },
            status: Status::Waiting,
        };
        proposals::save(&fx.places.proposals, &p).unwrap();
    }
    let stub = Stub::start(serve(COMMIT_2, tree_2(), 1234, v2_files())).await;
    assert_eq!(propose(&fx.places, &stub.fetcher(), NAME, now()).await.unwrap_err(), "queue_full");
    assert_eq!(stub.requests(), 0, "a refusal costs none of GitHub's 60 calls an hour");
}

#[tokio::test]
async fn a_second_update_of_the_same_install_waits_for_the_first() {
    let fx = Fx::new();
    fx.install_v1();
    let stub = Stub::start(serve(COMMIT_2, tree_2(), 1234, v2_files())).await;
    assert!(matches!(propose(&fx.places, &stub.fetcher(), NAME, now()).await, Ok(Outcome::Filed { .. })));
    let before = stub.requests();
    assert_eq!(propose(&fx.places, &stub.fetcher(), NAME, now()).await.unwrap_err(), "already_waiting");
    assert_eq!(stub.requests(), before, "the second asks GitHub nothing");
    assert_eq!(filed_updates(&fx).len(), 1);
}

#[tokio::test]
async fn a_person_filed_update_is_not_attributed_to_an_engine() {
    let fx = Fx::new();
    fx.install_v1();
    let stub = Stub::start(serve(COMMIT_2, tree_2(), 1234, v2_files())).await;
    assert!(matches!(propose(&fx.places, &stub.fetcher(), NAME, now()).await, Ok(Outcome::Filed { .. })));
    approve::invalidate_previews();
    let shown = approve::pending(&fx.places, now()).proposals.into_iter().find(|p| matches!(p.target, PreviewTarget::SkillInstall { .. })).expect("a card");
    // Not an engine's display name, and not the Agent's: the person's own words for themselves.
    assert_eq!(shown.asked_by.as_deref(), Some("You"));
    assert!(!records::sources(&fx.records()).is_empty());
}

// ---- the Agent cannot reach it ----------------------------------------------------------------------------------------------

fn rs_under(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            rs_under(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// What an Update is reached by, and what reads an install's staged file: neither is the Agent's.
const NAMES: &[&str] = &["propose_skill_update", "skill_source::update", "skill_source::swap", "swap::", "skill_source::{update", "skill_source::{swap", "propose_update", "PERSON_ASKER", "read_install_file", "install_file("];

fn names_one(text: &str) -> bool {
    NAMES.iter().any(|w| text.contains(w))
}

/// The Agent's own code: everything under `src/agent/`, and the files the MCP child runs.
fn the_agents_files() -> Vec<PathBuf> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rs_under(&src.join("agent"), &mut files);
    for f in ["agent.rs", "mod.rs", "tools.rs", "strings.rs", "limit.rs", "places.rs"] {
        files.push(src.join("mcp_server").join(f));
    }
    files
}

#[test]
fn the_agent_cannot_reach_propose_skill_update_or_read_install_file() {
    let files = the_agents_files();
    assert!(files.len() > 10, "the guard read {} files", files.len());
    let found: Vec<String> = files.iter().filter(|f| names_one(&fs::read_to_string(f).unwrap())).map(|f| f.display().to_string()).collect();
    assert!(found.is_empty(), "the Agent's code names an Update's command or the file reader: {found:?}");
    // A guard that cannot fail is decoration: the commands' own definitions are named by the same test.
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for owner in ["lib.rs", "skill_source/update.rs"] {
        assert!(names_one(&fs::read_to_string(src.join(owner)).unwrap()), "{owner} no longer holds one of the names: repoint the guard");
    }
}

#[test]
fn the_update_guard_fails_on_a_planted_violation() {
    for planted in ["let _ = crate::skill_source::update::propose;", "fn propose_skill_update() {}", "proposals::propose_update(p, ask, now)", "asked_by: Some(PERSON_ASKER)"] {
        assert!(names_one(planted), "{planted}");
    }
    assert!(!names_one("fn propose_install_skill() {}"));
}

#[test]
fn no_host_tool_names_an_update_in_its_table() {
    use tauri_app_lib::agent::host_tools::HOST_TOOLS;
    for (name, verbs) in HOST_TOOLS {
        assert!(!name.contains("update") && verbs.iter().all(|v| !v.contains("update")), "{name} {verbs:?}");
    }
}

#[test]
fn the_update_guard_names_the_swap_that_overwrites_the_store() {
    // S2b --dev review, finding 1: `skill_source::swap` was in no list.
    for planted in ["use crate::skill_source::swap;", "let _ = s::swap::update;", "use crate::skill_source::{update as u};", "let _ = swap::undo_update;"] {
        assert!(names_one(planted), "{planted}");
    }
}
