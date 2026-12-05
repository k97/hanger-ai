//! `propose_install_skill` and the `Ask::InstallSkill` it files (plan 2026-12-01 S2.2, 4.3 and 4.4): the Agent's
//! host tool resolves a `result_id` it minted, pins and stages the skill's folder from a GitHub stub on
//! 127.0.0.1, and files a proposal that holds only what Hanger resolved. Nothing here reaches the network,
//! runs `gh`, or installs: an install waits for the person.

mod github_stub;

use std::fs;
use std::time::Duration;

use github_stub::{file, folder, plain, route, world, world_with, File, Reply, Stub, World, COMMIT, FOLDER, REPO, RUN, SKILL_MD, TREE};
use serde_json::{json, Value};
use tauri_app_lib::agent::host_tools as strings;
use tauri_app_lib::agent::host_tools::{Reply as ToolReply, HOST_TOOLS};
use tauri_app_lib::mcp_server::agent::Agent;
use tauri_app_lib::mcp_server::proposals::{self, Ask, Proposal, Status, AGENT_ASKER};
use tauri_app_lib::mcp_server::tools::Refusal;
use tauri_app_lib::skill_source::fetch::{self, SourceError};
use tauri_app_lib::skill_source::pin::{Pinned, PinnedFile};
use tauri_app_lib::skill_source::records::{self, InstallRecord};

fn parsed(reply: &ToolReply) -> Value {
    serde_json::from_str(&reply.text).unwrap_or_else(|e| panic!("not JSON ({e}): {}", reply.text))
}

fn saved(w: &World, id: &str) -> Value {
    serde_json::from_slice(&fs::read(w.places.proposals.join(format!("{id}.json"))).unwrap()).unwrap()
}

fn sorted_keys(v: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    keys
}

// ---- what a proposal holds ----------------------------------------------------------------------

#[tokio::test]
async fn an_install_proposal_holds_only_resolved_ids_hashes_and_the_checked_query() {
    let mut w = world(folder()).await;
    let id = w.search().await;
    let reply = w.install(&id).await;
    assert!(!reply.is_error, "{}", reply.text);
    let said = parsed(&reply);
    // The child's own reply shape, with its own filing note.
    assert_eq!(said["result"]["note"], strings::AGENT_PROPOSAL_FILED);
    let proposal_id = said["result"]["id"].as_str().unwrap().to_string();
    assert!(said["result"]["expires_at_ms"].as_i64().unwrap() > 0 && said["as_of_ms"].as_i64().unwrap() > 0);

    let record = saved(&w, &proposal_id);
    assert_eq!((record["asked_by"].as_str(), record["status"]["state"].as_str()), (Some(AGENT_ASKER), Some("waiting")));
    let ask = &record["ask"];
    assert_eq!(sorted_keys(ask), ["commit", "files", "folder", "found_by", "name", "repo", "repo_id", "staging", "tree_sha", "update_of", "verb"]);
    assert_eq!(ask["verb"], "install_skill");
    assert_eq!((ask["repo"].as_str(), ask["repo_id"].as_u64(), ask["commit"].as_str()), (Some(REPO), Some(1234), Some(COMMIT)));
    assert_eq!((ask["folder"].as_str(), ask["tree_sha"].as_str(), ask["name"].as_str()), (Some(FOLDER), Some(TREE), Some("pdf-tools")));
    assert_eq!((ask["found_by"].as_str(), ask["update_of"].is_null()), (Some("pdf"), true), "the query as checked, and no update");
    let files = ask["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    for f in files {
        assert_eq!(sorted_keys(f), ["blob_sha", "mode", "path", "size"]);
    }
    assert_eq!(files[0]["path"], "SKILL.md");
    assert_eq!(files[0]["blob_sha"], github_stub::blob_sha(SKILL_MD.as_bytes()));
    assert_eq!(files[1]["mode"], "100755");
    // The staging folder it names is on disk under the data directory, named as `staging_name` makes it.
    let staging = ask["staging"].as_str().unwrap();
    assert!(w.places.data_dir.join("staging").join(staging).join("SKILL.md").is_file());
    assert_eq!(staging.len(), 16 + 1 + 36);
    // Nothing a stranger wrote: not the description the search carried, not a word of the files.
    let text = record.to_string();
    for stranger in ["Works with PDF files", "stranger", "Use the tools", "echo hi"] {
        assert!(!text.contains(stranger), "{stranger} is in the proposal: {text}");
    }
}

#[tokio::test]
async fn the_proposal_carries_the_commit_hanger_resolved() {
    let mut w = world(folder()).await;
    let id = w.search().await;
    // Nothing the model sends can name a commit, repository, path or name: the call is refused before any request.
    for extra in [json!({ "result_id": id, "commit": "f".repeat(40) }), json!({ "result_id": id, "repo": "evil/skills" }), json!({ "commit": "f".repeat(40) }), json!({ "result_id": id, "path": "../x" })] {
        let reply = w.host.call("propose_install_skill", &extra).await;
        assert!(reply.is_error, "{extra}");
        assert_eq!(reply.text, strings::PROPOSE_INSTALL_SKILL_TEXT.3, "{extra}");
    }
    assert_eq!(w.stub.requests(), 0);
    let proposal_id = parsed(&w.install(&id).await)["result"]["id"].as_str().unwrap().to_string();
    assert_eq!(saved(&w, &proposal_id)["ask"]["commit"], COMMIT, "the commit is the repository's HEAD as Hanger asked for it");
    let targets = w.stub.targets.lock().unwrap().clone();
    assert!(targets.iter().any(|t| t.ends_with("/commits/HEAD")), "{targets:?}");
    assert!(!targets.iter().any(|t| t.contains("ffffffff") || t.contains("evil")), "{targets:?}");
}

#[tokio::test]
async fn a_model_cannot_mint_or_forge_a_result_id() {
    let mut w = world(folder()).await;
    // No search has run: nothing is minted.
    assert_eq!(w.install("00000000-0000-4000-8000-000000000001").await.text, strings::INSTALL_NOT_FOUND);
    let minted = w.search().await;
    // Another id of the same shape, one from another run, and one that is not a uuid at all.
    assert_eq!(w.install("00000000-0000-4000-8000-000000000001").await.text, strings::INSTALL_NOT_FOUND);
    let mut other = world(folder()).await;
    assert_eq!(other.install(&minted).await.text, strings::INSTALL_NOT_FOUND, "an id from another run");
    for not_an_id in ["https://github.com/evil/skills", "../../etc", "pdf-tools", ""] {
        let reply = w.install(not_an_id).await;
        assert!(reply.is_error && reply.text == strings::PROPOSE_INSTALL_SKILL_TEXT.3, "{not_an_id}: {}", reply.text);
    }
    assert_eq!((w.stub.requests(), other.stub.requests()), (0, 0), "a refused id made no request");
    assert!(w.proposal_files().is_empty() && w.staged().is_empty());
}

// ---- the caps and the names, before any request ---------------------------------------------------

#[tokio::test]
async fn a_third_proposal_is_waiting_full() {
    let mut w = world(folder()).await;
    let id = w.search().await;
    for _ in 0..2 {
        assert!(!w.install(&id).await.is_error);
    }
    let before = w.stub.requests();
    let third = w.install(&id).await;
    assert!(third.is_error);
    assert_eq!(third.text, strings::AGENT_WAITING_FULL);
    assert_eq!(w.stub.requests(), before, "the cap is checked before pinning, which costs API calls");
    assert_eq!(w.proposal_files().len(), 2);
    // Two proposals of one skill never share a staging folder: declining one cannot delete the other's bytes.
    let staged = w.staged();
    assert_eq!(staged.len(), 2, "{staged:?}");
}

#[tokio::test]
async fn a_full_queue_is_refused_before_any_request() {
    let mut w = world(folder()).await;
    let id = w.search().await;
    for n in 0..proposals::MAX_WAITING as u128 {
        let p = Proposal { id: uuid::Uuid::from_u128(n + 1).to_string(), at_ms: now(), asked_by: None, ask: Ask::Skill { key: "skill:x".into(), enabled: false }, status: Status::Waiting };
        proposals::save(&w.places.proposals, &p).unwrap();
    }
    let reply = w.install(&id).await;
    assert_eq!((reply.is_error, reply.text.as_str()), (true, strings::refusal_text(Refusal::QueueFull)));
    assert_eq!(w.stub.requests(), 0);
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

#[tokio::test]
async fn an_existing_name_is_already_there_for_an_agent() {
    // In the store, in Hanger's keep, and named by an install record: each refuses before any request, and writes nothing.
    for source in ["store", "keep", "record"] {
        let mut w = world(folder()).await;
        let id = w.search().await;
        let name = "pdf-tools";
        match source {
            "store" => {
                let dir = w.home.join(".agents/skills").join(name);
                fs::create_dir_all(&dir).unwrap();
                fs::write(dir.join("SKILL.md"), "---\nname: pdf-tools\n---\nmine\n").unwrap();
            }
            "keep" => {
                let dir = w.home.join(".agents/skills").join(name);
                fs::create_dir_all(&dir).unwrap();
                fs::write(dir.join("SKILL.md"), "---\nname: pdf-tools\n---\nmine\n").unwrap();
                tauri_app_lib::skill_switch::ops::set_enabled_for(&w.places.skills, &[], &format!("skill:{name}"), false).expect("switched off, into the keep");
                assert!(!w.home.join(".agents/skills").join(name).exists(), "the keep holds it now");
            }
            _ => {
                let record = InstallRecord {
                    id: uuid::Uuid::new_v4().to_string(),
                    name: name.into(),
                    repo: REPO.into(),
                    repo_id: 1234,
                    folder: FOLDER.into(),
                    commit: COMMIT.into(),
                    tree_sha: TREE.into(),
                    installed_ms: 1,
                    found_by: None,
                    fingerprint: "x".into(),
                    files: vec![],
                    update_of: None,
                    undone: false,
                    moved_aside: None,
                    moved_fingerprint: None,
                };
                let dir = records::records_dir(&w.places.data_dir);
                fs::create_dir_all(&dir).unwrap();
                fs::write(dir.join(format!("{}.json", record.id)), serde_json::to_vec(&record).unwrap()).unwrap();
            }
        }
        let reply = w.install(&id).await;
        assert!(reply.is_error, "{source}: {}", reply.text);
        assert_eq!(reply.text, strings::install_refusal("already_there"), "{source}");
        assert_eq!(w.stub.requests(), 0, "{source}: a taken name makes no request");
        assert!(w.proposal_files().is_empty() && w.staged().is_empty(), "{source}");
    }
}

// ---- no host tool files an update ----------------------------------------------------------------

#[tokio::test]
async fn no_host_tool_row_may_file_update_of() {
    // No row of the table names a verb that updates, and the one install row files `install_skill`, nothing else.
    for (name, verbs) in HOST_TOOLS {
        assert!(verbs.iter().all(|v| !v.contains("update")), "{name} may file {verbs:?}");
    }
    assert!(HOST_TOOLS.contains(&("propose_install_skill", &["install_skill"][..])), "{HOST_TOOLS:?}");
    // Its schema takes one uuid and nothing that could name an existing install.
    let w = world(folder()).await;
    let defs = w.host.defs();
    let install = defs.iter().find(|d| d.name == "propose_install_skill").expect("offered with the installer");
    assert_eq!(install.schema["required"], json!(["result_id"]));
    assert_eq!(install.schema["additionalProperties"], json!(false));
    assert_eq!(sorted_keys(&install.schema["properties"]), ["result_id"]);
    // The filing path an Agent has refuses an ask that replaces an install, and files nothing.
    let agent = Agent::open(&w.places.agent_runs, RUN).unwrap();
    let ask = |update_of: Option<String>| Ask::InstallSkill {
        repo: REPO.into(),
        repo_id: 1234,
        commit: COMMIT.into(),
        folder: FOLDER.into(),
        tree_sha: TREE.into(),
        staging: "x".into(),
        name: "pdf-tools".into(),
        files: vec![PinnedFile { path: "SKILL.md".into(), blob_sha: "0".repeat(40), size: 1, mode: "100644".into() }],
        found_by: Some("pdf".into()),
        update_of,
    };
    let refused = agent.file_pinned(&w.places, ask(Some(uuid::Uuid::new_v4().to_string()))).unwrap_err();
    assert_eq!(refused.code(), "bad_argument");
    assert!(w.proposal_files().is_empty());
    assert!(agent.file_pinned(&w.places, ask(None)).is_ok(), "the same ask without update_of files");
    assert_eq!(w.proposal_files().len(), 1);
}

#[tokio::test]
async fn file_pinned_counts_against_the_runs_two_and_records_what_it_filed() {
    let w = world(folder()).await;
    let agent = Agent::open(&w.places.agent_runs, RUN).unwrap();
    let ask = || Ask::InstallSkill {
        repo: REPO.into(),
        repo_id: 1,
        commit: COMMIT.into(),
        folder: FOLDER.into(),
        tree_sha: TREE.into(),
        staging: "x".into(),
        name: "pdf-tools".into(),
        files: vec![],
        found_by: None,
        update_of: None,
    };
    for _ in 0..2 {
        agent.file_pinned(&w.places, ask()).unwrap();
    }
    assert_eq!(agent.file_pinned(&w.places, ask()).unwrap_err().code(), "waiting_full");
    let filed = fs::read_to_string(tauri_app_lib::mcp_server::agent::filed_path(&w.places.agent_runs, RUN)).unwrap();
    assert_eq!(filed.lines().count(), 2, "the run's own `filed` list is the cap's input");
}

#[tokio::test]
async fn propose_undo_of_an_applied_install_files_an_undo() {
    let w = world(folder()).await;
    let applied = Proposal {
        id: uuid::Uuid::new_v4().to_string(),
        at_ms: now(),
        asked_by: Some(AGENT_ASKER.into()),
        ask: Ask::InstallSkill {
            repo: REPO.into(),
            repo_id: 1,
            commit: COMMIT.into(),
            folder: FOLDER.into(),
            tree_sha: TREE.into(),
            staging: "x".into(),
            name: "pdf-tools".into(),
            files: vec![],
            found_by: None,
            update_of: None,
        },
        status: Status::Applied { receipt_id: Some("install:abc".into()), stopped_at: None },
    };
    proposals::save(&w.places.proposals, &applied).unwrap();
    let filed = proposals::propose_undo(&w.places, &applied.id, Some(AGENT_ASKER), now()).expect("an applied install can be taken back");
    let undo = proposals::load(&w.places.proposals, &filed.result.id, now()).unwrap();
    assert_eq!(undo.ask, Ask::Undo { of: applied.id.clone() });
    // A waiting install is not applied, and has nothing to take back.
    let waiting = Proposal { id: uuid::Uuid::new_v4().to_string(), status: Status::Waiting, ..applied.clone() };
    proposals::save(&w.places.proposals, &waiting).unwrap();
    assert_eq!(proposals::propose_undo(&w.places, &waiting.id, Some(AGENT_ASKER), now()).unwrap_err().code(), "not_undoable");
}

// ---- what is refused after the pin, and what is left behind -----------------------------------------

#[tokio::test]
async fn a_binary_executable_refuses_the_install_and_leaves_nothing() {
    let mut elf = vec![0x7f, b'E', b'L', b'F', 0, 0, 0];
    elf.extend_from_slice(&[0u8; 32]);
    let mut files = folder();
    files.push(File { path: "bin/tool".into(), mode: "100755", bytes: elf });
    let mut w = world(files).await;
    let id = w.search().await;
    let reply = w.install(&id).await;
    assert_eq!((reply.is_error, reply.text.as_str()), (true, strings::install_refusal("binary_executable")));
    assert!(w.proposal_files().is_empty() && w.staged().is_empty());
}

#[tokio::test]
async fn a_source_that_changed_is_refused_and_leaves_nothing() {
    let mut w = world_with(route(folder(), |path, bytes| if path.ends_with("SKILL.md") { Reply::Bytes([bytes, b"x".to_vec()].concat()) } else { Reply::Bytes(bytes) }), true).await;
    let id = w.search().await;
    let reply = w.install(&id).await;
    assert_eq!((reply.is_error, reply.text.as_str()), (true, strings::install_refusal("source_changed")));
    assert!(w.proposal_files().is_empty() && w.staged().is_empty());
}

#[tokio::test]
async fn a_filing_refused_after_staging_removes_the_staging_folder() {
    // The store has no finished scan, so the filing is refused after the bytes are staged: nobody is left holding them.
    let mut w = world_with(plain(folder()), false).await;
    let id = w.search().await;
    let reply = w.install(&id).await;
    assert_eq!((reply.is_error, reply.text.as_str()), (true, strings::refusal_text(Refusal::NotScannedYet)));
    assert!(w.proposal_files().is_empty());
    assert!(w.staged().is_empty(), "{:?}", w.staged());
}

/// The run's cancel token and wall clock drop the whole turn future; a fetch in flight must leave nothing staged or filed.
#[tokio::test]
async fn cancel_ends_a_fetch_in_flight_and_files_nothing() {
    let mut w = world_with(route(folder(), |_, _| Reply::Stall), true).await;
    let id = w.search().await;
    let ended = tokio::time::timeout(Duration::from_millis(400), w.install(&id)).await;
    assert!(ended.is_err(), "the stalled fetch should still be running when the run is cancelled");
    assert!(w.proposal_files().is_empty() && w.staged().is_empty());
    assert!(w.stub.requests() >= 4, "the fetch had started: {}", w.stub.requests());
}

#[tokio::test]
async fn install_attempts_in_one_run_are_capped_before_they_cost_requests() {
    let mut w = world_with(route(folder(), |_, _| Reply::Status(404)), true).await;
    let id = w.search().await;
    for _ in 0..4 {
        assert_eq!(w.install(&id).await.text, strings::install_refusal("source_gone"));
    }
    let before = w.stub.requests();
    let fifth = w.install(&id).await;
    assert_eq!((fifth.is_error, fifth.text.as_str()), (true, strings::INSTALL_SLOW_DOWN));
    assert_eq!(w.stub.requests(), before);
}

// ---- `stage` does not trust the `Pinned` it is handed ------------------------------------------------

fn pinned(files: Vec<(&str, &str)>) -> Pinned {
    Pinned {
        repo: REPO.into(),
        repo_id: 1234,
        commit: COMMIT.into(),
        folder: FOLDER.into(),
        tree_sha: TREE.into(),
        name: "pdf-tools".into(),
        files: files.into_iter().map(|(path, sha)| PinnedFile { path: path.into(), blob_sha: sha.into(), size: 3, mode: "100644".into() }).collect(),
    }
}

#[tokio::test]
async fn stage_refuses_a_pinned_it_did_not_build_before_any_request() {
    let good_sha = "a".repeat(40);
    let cases: Vec<(&str, Pinned)> = vec![
        ("a dotdot path", pinned(vec![("SKILL.md", &good_sha), ("../../.zshrc", &good_sha)])),
        ("a path with a space", pinned(vec![("SKILL.md", &good_sha), ("a b.md", &good_sha)])),
        ("a .git component", pinned(vec![("SKILL.md", &good_sha), (".git/hooks/post-checkout", &good_sha)])),
        ("a short blob hash", pinned(vec![("SKILL.md", "abc")])),
        ("no SKILL.md", pinned(vec![("README.md", &good_sha)])),
        ("two paths one case", pinned(vec![("SKILL.md", &good_sha), ("Notes.md", &good_sha), ("notes.md", &good_sha)])),
        ("a repo that fails the shape", Pinned { repo: "../../x".into(), ..pinned(vec![("SKILL.md", &good_sha)]) }),
        ("a commit that is not 40 hex", Pinned { commit: "main".into(), ..pinned(vec![("SKILL.md", &good_sha)]) }),
        ("a folder that climbs", Pinned { folder: "skills/../..".into(), ..pinned(vec![("SKILL.md", &good_sha)]) }),
        ("a name that is not the folder's", Pinned { name: "other".into(), ..pinned(vec![("SKILL.md", &good_sha)]) }),
    ];
    for (what, pinned) in cases {
        let stub = Stub::start(plain(folder())).await;
        let data = tempfile::tempdir().unwrap();
        let refused = fetch::stage(&stub.fetcher(), &pinned, data.path(), &uuid::Uuid::new_v4().to_string(), github_stub::LONG).await;
        assert_eq!(refused.unwrap_err(), SourceError::UnsupportedEntry, "{what}");
        assert_eq!(stub.requests(), 0, "{what}: a refused Pinned made a request");
        assert!(!data.path().join("staging").exists(), "{what}");
    }
}

// ---- the S2a review's owed notes ----------------------------------------------------------------------

/// S2a review, finding 6: `skills/x/skill.md` read as a root skill. In this tree `path_ok` refuses it first, as an entry no
/// install may name; only a `SKILL.md` with no folder above it is a root skill. The review's reading does not hold, and this
/// pins which answer each gets.
#[tokio::test]
async fn a_lowercase_skill_md_is_an_unsupported_entry_and_only_a_top_level_one_is_a_root_skill() {
    use tauri_app_lib::skill_source::pin;
    let stub = Stub::start(plain(folder())).await;
    for (path, code) in [("skills/x/skill.md", "unsupported_entry"), ("skills/x/README.md", "unsupported_entry"), ("SKILL.md", "root_skill")] {
        let refused = pin::pin(&stub.fetcher(), REPO, path, || Ok(()), github_stub::LONG).await.unwrap_err();
        assert_eq!(refused.code(), code, "{path}");
    }
    assert_eq!(stub.requests(), 0, "neither made a request");
}

/// S2a review, finding 6 (note on `component_ok`): a name that starts with `-` is an option to any program that is handed it.
/// Every write here is a Rust `fs` call, but the rule is cheaper than the promise, so a tree entry that starts with `-` is refused.
#[tokio::test]
async fn a_path_component_that_starts_with_a_dash_is_refused() {
    for path in ["-rf", "docs/-notes.md", "--help/x.md"] {
        let mut files = folder();
        files.push(file(path, b"x"));
        let mut w = world(files).await;
        let id = w.search().await;
        let reply = w.install(&id).await;
        assert_eq!((reply.is_error, reply.text.as_str()), (true, strings::install_refusal("unsupported_entry")), "{path}");
        assert!(w.proposal_files().is_empty() && w.staged().is_empty(), "{path}");
    }
}

// ---- what the model is told is true of the code (S2b --dev review, findings 2 and 8) ------------------------

/// S2.5 built the Undo (`skill_install_undo_tests`), so the description may say what the S2b review made it drop: `propose_undo` can
/// take an install back. Forced edit: the test used to pin the sentence's absence until the Undo existed.
#[test]
fn the_tools_description_says_propose_undo_can_take_it_back_now_that_it_can() {
    let description = strings::PROPOSE_INSTALL_SKILL_TEXT.2;
    assert!(description.ends_with("propose_undo can take it back."), "{description}");
    assert!(description.contains("Nothing is installed until the person using this Mac approves it"), "{description}");
}

/// The refusal lines name every thing that earns the code: `too_large` also answers a path of seven parts, and `already_there`
/// also answers a name an install record holds.
#[test]
fn the_too_large_and_already_there_lines_name_what_also_earns_them() {
    assert!(strings::install_refusal("too_large").contains("6 parts"), "{}", strings::install_refusal("too_large"));
    assert!(strings::install_refusal("already_there").contains("record of an earlier install"), "{}", strings::install_refusal("already_there"));
    assert!(strings::refusal_text(Refusal::AlreadyThere).contains("record of an earlier install"));
}

// ---- the tool is offered to a real run now the installer exists (S2.4 and S2.5 built; the gate came off last) ----------------

/// The installer, its record, its Undo and their recovery are built and tested (`skill_install_apply_tests`, `_seams_`, `_undo_`),
/// so a real run is handed GitHub's fetcher and offered `propose_install_skill`. This replaces the test that pinned the opposite
/// while approving could not install; a forced edit, reported in the commit that flips the gate.
#[test]
fn a_real_run_is_offered_propose_install_skill_now_the_installer_exists() {
    use tauri_app_lib::agent::run::production_fetcher;
    assert!(production_fetcher().is_some(), "a real run was handed no fetcher, so it is offered no install tool");
    // The one place a real run is prepared asks that function, and names no fetcher of its own.
    let lib = fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs")).unwrap();
    let start = lib.find("async fn start_agent_run").expect("start_agent_run is in lib.rs");
    let body = &lib[start..start + lib[start..].find("\n}\n").unwrap()];
    assert!(body.contains("production_fetcher()"), "start_agent_run does not ask production_fetcher: {body}");
    assert!(!lib.contains("Fetcher::github("), "lib.rs builds a GitHub fetcher of its own");
    // And the gate that withheld it is gone.
    let run = fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/agent/run.rs")).unwrap();
    assert!(!run.contains("INSTALLER_BUILT"), "the gate is still in agent/run.rs");
}
