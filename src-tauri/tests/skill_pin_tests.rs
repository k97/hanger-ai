//! `skill_source::pin` and `skill_source::fetch` (plan S2.1, 4.3): pin one skill folder to a commit
//! Hanger resolved, check the folder against the caps, fetch and hash-check every file, stage the
//! verified bytes. Every call goes to a stub on 127.0.0.1; no test reaches the network.
//!
//! The stub's replies are written by hand from the shapes recorded in plan 3.4 (`GET /repos/{o}/{r}`,
//! `commits/HEAD`, `git/trees/{commit}:{folder}?recursive=1`, the raw host). They are not a recording of
//! GitHub: a real tree and blob response is S4's.

use std::collections::HashMap;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sha1::{Digest, Sha1};
use tauri_app_lib::skill_source::fetch::{self, Fetcher, SourceError};
use tauri_app_lib::skill_source::pin::{self, Pinned};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const COMMIT: &str = "c6c7ee0fccacd621aa968a4aa2a486caafe6e794";
const TREE: &str = "5555555555555555555555555555555555555555";
const SKILL_MD: &str = "---\nname: eyeball\ndescription: Look at things\n---\nBody\n";
const LONG: Duration = Duration::from_secs(30);

fn blob_sha(bytes: &[u8]) -> String {
    let mut h = Sha1::new();
    h.update(format!("blob {}\0", bytes.len()).as_bytes());
    h.update(bytes);
    hex::encode(h.finalize())
}

// ---- the stub ------------------------------------------------------------------------------------

#[derive(Clone)]
enum Reply {
    Json(u16, String),
    Bytes(Vec<u8>),
    Status(u16),
    Redirect(String),
    /// Headers say 100000 bytes; the body never arrives.
    Stall,
    /// No Content-Length and no end: 16 KiB at a time until the client hangs up, the bytes written counted.
    Endless(Arc<AtomicUsize>),
}

struct Seen {
    target: String,
    headers: Vec<(String, String)>,
}

struct Stub {
    api: String,
    raw: String,
    seen: Arc<Mutex<Vec<Seen>>>,
    connections: Arc<AtomicUsize>,
}

impl Stub {
    /// One origin serves both hosts: the API under `/api`, the raw host under `/raw`.
    async fn start(route: impl Fn(&str) -> Reply + Send + Sync + 'static) -> Stub {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let connections = Arc::new(AtomicUsize::new(0));
        let (log, count, route) = (seen.clone(), connections.clone(), Arc::new(route));
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else { return };
                count.fetch_add(1, Ordering::SeqCst);
                let (log, route) = (log.clone(), route.clone());
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut chunk = [0u8; 4096];
                    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
                        match stream.read(&mut chunk).await {
                            Ok(0) | Err(_) => return,
                            Ok(n) => buf.extend_from_slice(&chunk[..n]),
                        }
                    }
                    let head = String::from_utf8_lossy(&buf).into_owned();
                    let mut lines = head.split("\r\n");
                    let target = lines.next().unwrap_or("").split(' ').nth(1).unwrap_or("").to_string();
                    let headers = lines
                        .take_while(|l| !l.is_empty())
                        .filter_map(|l| l.split_once(':'))
                        .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string()))
                        .collect();
                    log.lock().unwrap().push(Seen { target: target.clone(), headers });
                    let reply = route(&target);
                    let (status, extra, body): (u16, String, Vec<u8>) = match reply {
                        Reply::Json(s, j) => (s, "Content-Type: application/json\r\n".into(), j.into_bytes()),
                        Reply::Bytes(b) => (200, String::new(), b),
                        Reply::Status(s) => (s, String::new(), Vec::new()),
                        Reply::Redirect(to) => (302, format!("Location: {to}\r\n"), Vec::new()),
                        Reply::Endless(written) => {
                            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n").await;
                            let chunk = [b'x'; 16 * 1024];
                            // Throttled, so a client with no cap buffers a few tens of MiB before the test's deadline, not gigabytes.
                            while stream.write_all(&chunk).await.is_ok() {
                                written.fetch_add(chunk.len(), Ordering::SeqCst);
                                tokio::time::sleep(Duration::from_millis(1)).await;
                            }
                            return;
                        }
                        Reply::Stall => {
                            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100000\r\nConnection: close\r\n\r\npartial").await;
                            std::future::pending::<()>().await;
                            return;
                        }
                    };
                    let head = format!("HTTP/1.1 {status} X\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = stream.write_all(head.as_bytes()).await;
                    let _ = stream.write_all(&body).await;
                });
            }
        });
        Stub { api: format!("{base}/api"), raw: format!("{base}/raw"), seen, connections }
    }

    fn fetcher(&self) -> Fetcher {
        Fetcher::with_bases(&self.api, &self.raw).unwrap()
    }

    fn targets(&self) -> Vec<String> {
        self.seen.lock().unwrap().iter().map(|s| s.target.clone()).collect()
    }
}

// ---- a repository the stub serves ----------------------------------------------------------------

struct File {
    path: String,
    mode: &'static str,
    bytes: Vec<u8>,
    /// What the tree says its blob hash is, when it should not be the true one.
    claimed: Option<String>,
}

fn file(path: &str, bytes: &[u8]) -> File {
    File { path: path.into(), mode: "100644", bytes: bytes.to_vec(), claimed: None }
}

struct Repo {
    full_name: String,
    archived: bool,
    visibility: &'static str,
    /// Raw entries as GitHub would list them, for the shapes a `File` cannot be (links, submodules, trees).
    extra: Vec<serde_json::Value>,
    files: Vec<File>,
    head: &'static str,
    truncated: bool,
}

impl Repo {
    fn new(files: Vec<File>) -> Repo {
        Repo { full_name: "github/awesome-copilot".into(), archived: false, visibility: "public", extra: vec![], files, head: COMMIT, truncated: false }
    }

    fn tree_json(&self) -> String {
        let mut entries: Vec<serde_json::Value> = self
            .files
            .iter()
            .map(|f| {
                serde_json::json!({
                    "path": f.path, "mode": f.mode, "type": "blob",
                    "sha": f.claimed.clone().unwrap_or_else(|| blob_sha(&f.bytes)), "size": f.bytes.len(),
                })
            })
            .collect();
        entries.extend(self.extra.clone());
        serde_json::json!({ "sha": TREE, "tree": entries, "truncated": self.truncated }).to_string()
    }

    /// The route: `/api/repos/github/awesome-copilot[/commits/HEAD|/git/trees/..]` and `/raw/github/awesome-copilot/<commit>/<path>`.
    fn route(self, folder: &'static str) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
        let by_path: HashMap<String, Vec<u8>> = self.files.iter().map(|f| (format!("/raw/github/awesome-copilot/{COMMIT}/{folder}/{}", f.path), f.bytes.clone())).collect();
        let tree = self.tree_json();
        move |target: &str| {
            let path = target.split('?').next().unwrap_or("");
            if path == "/api/repos/github/awesome-copilot" {
                return Reply::Json(
                    200,
                    serde_json::json!({ "id": 1234, "full_name": self.full_name, "default_branch": "main", "archived": self.archived, "fork": false, "visibility": self.visibility }).to_string(),
                );
            }
            if path == "/api/repos/github/awesome-copilot/commits/HEAD" {
                return Reply::Json(200, serde_json::json!({ "sha": self.head, "commit": { "tree": { "sha": "9999999999999999999999999999999999999999" } } }).to_string());
            }
            if path == format!("/api/repos/github/awesome-copilot/git/trees/{}:{folder}", self.head) && target.ends_with("?recursive=1") {
                return Reply::Json(200, tree.clone());
            }
            match by_path.get(path) {
                Some(bytes) => Reply::Bytes(bytes.clone()),
                None => Reply::Status(404),
            }
        }
    }
}

const FOLDER: &str = "skills/eyeball";
const SKILL_PATH: &str = "skills/eyeball/SKILL.md";
const REPO: &str = "github/awesome-copilot";

async fn serve(repo: Repo) -> Stub {
    Stub::start(repo.route(FOLDER)).await
}

async fn pin_it(stub: &Stub) -> Result<Pinned, SourceError> {
    pin::pin(&stub.fetcher(), REPO, SKILL_PATH, || Ok(()), LONG).await
}

fn simple() -> Repo {
    Repo::new(vec![file("SKILL.md", SKILL_MD.as_bytes()), File { path: "tools/eyeball.py".into(), mode: "100755", bytes: b"#!/usr/bin/env python3\nprint(1)\n".to_vec(), claimed: None }])
}

fn code(r: Result<impl std::fmt::Debug, SourceError>) -> &'static str {
    r.unwrap_err().code()
}

// ---- pin: what is refused ------------------------------------------------------------------------

#[tokio::test]
async fn a_simple_folder_pins_with_its_files_and_the_commit_hanger_resolved() {
    let stub = serve(simple()).await;
    let pinned = pin_it(&stub).await.unwrap();
    assert_eq!((pinned.repo.as_str(), pinned.repo_id, pinned.commit.as_str()), (REPO, 1234, COMMIT));
    assert_eq!((pinned.folder.as_str(), pinned.name.as_str(), pinned.tree_sha.as_str()), (FOLDER, "eyeball", TREE));
    let paths: Vec<&str> = pinned.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(paths, ["SKILL.md", "tools/eyeball.py"]);
    assert_eq!(pinned.files[1].mode, "100755");
    assert_eq!(pinned.files[0].blob_sha, blob_sha(SKILL_MD.as_bytes()));
}

#[tokio::test]
async fn the_commit_comes_from_commits_head_not_from_the_result() {
    // `pin` takes no commit at all; the commit is whatever HEAD answers, and every later call carries it.
    let stub = serve(simple()).await;
    let pinned = pin_it(&stub).await.unwrap();
    assert_eq!(pinned.commit, COMMIT);
    let targets = stub.targets();
    assert!(targets.contains(&"/api/repos/github/awesome-copilot/commits/HEAD".to_string()), "{targets:?}");
    assert!(targets.iter().any(|t| t.contains(&format!("/git/trees/{COMMIT}:"))), "{targets:?}");
    // The decoy tree sha the commit answer carried is not what the folder's own tree reported.
    assert_ne!(pinned.tree_sha, "9999999999999999999999999999999999999999");
}

#[tokio::test]
async fn the_path_scoped_tree_is_the_call_made_not_the_recursive_repository_tree() {
    let stub = serve(simple()).await;
    pin_it(&stub).await.unwrap();
    let targets = stub.targets();
    assert!(targets.contains(&format!("/api/repos/github/awesome-copilot/git/trees/{COMMIT}:{FOLDER}?recursive=1")), "{targets:?}");
    assert!(!targets.iter().any(|t| t.contains("/git/trees/") && !t.contains(':')), "a whole-repository tree was asked for: {targets:?}");
    assert_eq!(targets.len(), 3, "three API calls pin one skill: {targets:?}");
}

#[tokio::test]
async fn symlink_entry_is_refused() {
    let mut repo = simple();
    repo.extra.push(serde_json::json!({ "path": "scripts", "mode": "120000", "type": "blob", "sha": "a".repeat(40), "size": 9 }));
    assert_eq!(code(pin_it(&serve(repo).await).await), "unsupported_entry");
}

#[tokio::test]
async fn submodule_entry_is_refused() {
    let mut repo = simple();
    repo.extra.push(serde_json::json!({ "path": "vendor", "mode": "160000", "type": "commit", "sha": "a".repeat(40) }));
    assert_eq!(code(pin_it(&serve(repo).await).await), "unsupported_entry");
}

#[tokio::test]
async fn dotdot_component_is_refused() {
    let mut repo = simple();
    repo.files.push(file("a/../../.zshrc", b"x"));
    assert_eq!(code(pin_it(&serve(repo).await).await), "unsupported_entry");
}

#[tokio::test]
async fn dot_git_component_is_refused() {
    let mut repo = simple();
    repo.files.push(file("a/.git/hooks/post-checkout", b"x"));
    assert_eq!(code(pin_it(&serve(repo).await).await), "unsupported_entry");
    let mut repo = simple();
    repo.files.push(file(".github/workflows/x.yml", b"x"));
    assert_eq!(code(pin_it(&serve(repo).await).await), "unsupported_entry");
}

#[tokio::test]
async fn a_component_outside_the_allowed_characters_or_over_100_is_refused() {
    for bad in ["a b.txt", "caf\u{e9}.md", "x\u{202e}y.md", &format!("{}.md", "n".repeat(101))] {
        let mut repo = simple();
        repo.files.push(file(bad, b"x"));
        assert_eq!(code(pin_it(&serve(repo).await).await), "unsupported_entry", "{bad:?}");
    }
}

#[tokio::test]
async fn case_collision_is_refused() {
    // Two files whose names differ only in case, and two whose directories do.
    let mut repo = simple();
    repo.files.push(file("Notes.md", b"a"));
    repo.files.push(file("notes.md", b"b"));
    assert_eq!(code(pin_it(&serve(repo).await).await), "unsupported_entry");
    let mut repo = simple();
    repo.files.push(file("Docs/x.md", b"a"));
    repo.files.push(file("docs/y.md", b"b"));
    assert_eq!(code(pin_it(&serve(repo).await).await), "unsupported_entry");
}

#[tokio::test]
async fn an_entry_that_is_neither_a_file_nor_a_folder_mode_is_refused() {
    let mut repo = simple();
    repo.files.push(File { path: "odd".into(), mode: "100664", bytes: b"x".to_vec(), claimed: None });
    assert_eq!(code(pin_it(&serve(repo).await).await), "unsupported_entry");
}

#[tokio::test]
async fn a_201st_file_is_too_large() {
    let mut files = vec![file("SKILL.md", SKILL_MD.as_bytes())];
    files.extend((0..199).map(|i| file(&format!("f{i}.md"), b"x")));
    assert!(pin_it(&serve(Repo::new(files)).await).await.is_ok(), "200 files fit");
    let mut files = vec![file("SKILL.md", SKILL_MD.as_bytes())];
    files.extend((0..200).map(|i| file(&format!("f{i}.md"), b"x")));
    assert_eq!(code(pin_it(&serve(Repo::new(files)).await).await), "too_large");
}

#[tokio::test]
async fn a_257_kib_file_is_too_large() {
    let at_cap = vec![b'a'; 256 * 1024];
    let mut repo = simple();
    repo.files.push(file("big.md", &at_cap));
    assert!(pin_it(&serve(repo).await).await.is_ok(), "256 KiB fits");
    let mut repo = simple();
    repo.files.push(file("big.md", &vec![b'a'; 256 * 1024 + 1]));
    assert_eq!(code(pin_it(&serve(repo).await).await), "too_large");
}

#[tokio::test]
async fn a_3_mib_folder_is_too_large() {
    let mut repo = simple();
    for i in 0..12 {
        repo.files.push(file(&format!("part{i}.md"), &vec![b'a'; 256 * 1024]));
    }
    assert_eq!(code(pin_it(&serve(repo).await).await), "too_large");
}

#[tokio::test]
async fn a_tree_deeper_than_six_is_too_large_and_a_truncated_tree_is_refused() {
    let mut repo = simple();
    repo.files.push(file("a/b/c/d/e/f/g.md", b"x"));
    assert_eq!(code(pin_it(&serve(repo).await).await), "too_large");
    let mut repo = simple();
    repo.truncated = true;
    assert_eq!(code(pin_it(&serve(repo).await).await), "too_large");
}

#[tokio::test]
async fn a_root_skill_is_refused() {
    let stub = serve(simple()).await;
    let r = pin::pin(&stub.fetcher(), REPO, "SKILL.md", || Ok(()), LONG).await;
    assert_eq!(code(r), "root_skill");
    assert_eq!(stub.connections.load(Ordering::SeqCst), 0, "a root skill is refused before any request");
}

#[tokio::test]
async fn a_renamed_repo_is_repo_moved() {
    // A rename answers 301 and the client follows nothing; a repository that answers under another name is the same.
    let stub = Stub::start(|t| if t == "/api/repos/github/awesome-copilot" { Reply::Redirect("/api/repositories/1234".into()) } else { Reply::Status(404) }).await;
    assert_eq!(code(pin_it(&stub).await), "repo_moved");
    assert_eq!(stub.targets(), ["/api/repos/github/awesome-copilot"], "the redirect was followed");
    let mut repo = simple();
    repo.full_name = "someone-else/renamed".into();
    assert_eq!(code(pin_it(&serve(repo).await).await), "repo_moved");
}

#[tokio::test]
async fn an_archived_repo_is_refused() {
    let mut repo = simple();
    repo.archived = true;
    assert_eq!(code(pin_it(&serve(repo).await).await), "archived");
}

#[tokio::test]
async fn a_private_repo_is_refused() {
    let mut repo = simple();
    repo.visibility = "private";
    assert_eq!(code(pin_it(&serve(repo).await).await), "not_public");
}

#[tokio::test]
async fn a_folder_without_a_skill_md_is_source_gone() {
    let repo = Repo::new(vec![file("README.md", b"x")]);
    assert_eq!(code(pin_it(&serve(repo).await).await), "source_gone");
}

#[tokio::test]
async fn a_rate_limited_api_and_an_unreadable_reply_have_their_own_codes() {
    let stub = Stub::start(|_| Reply::Json(403, r#"{"message":"API rate limit exceeded"}"#.into())).await;
    assert_eq!(code(pin_it(&stub).await), "rate_limited");
    let stub = Stub::start(|_| Reply::Json(200, "not json".into())).await;
    assert_eq!(code(pin_it(&stub).await), "unreachable");
}

#[tokio::test]
async fn a_folder_with_a_question_mark_or_dotdot_is_refused_before_any_request() {
    let stub = serve(simple()).await;
    for path in ["skills/a?b/SKILL.md", "skills/../SKILL.md", "skills/a#b/SKILL.md", "skills/%2e%2e/SKILL.md", "skills//SKILL.md", "/skills/SKILL.md", "skills/.git/SKILL.md"] {
        let r = pin::pin(&stub.fetcher(), REPO, path, || Ok(()), LONG).await;
        assert_eq!(code(r), "unsupported_entry", "{path}");
    }
    for repo in ["github/awesome copilot", "github/a?b", "../etc", "mintlify.com/mintlify"] {
        let r = pin::pin(&stub.fetcher(), repo, SKILL_PATH, || Ok(()), LONG).await;
        assert_eq!(code(r), "unsupported_entry", "{repo}");
    }
    assert_eq!(stub.connections.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_folder_name_that_fails_the_name_rule_is_refused_before_any_request() {
    let stub = serve(simple()).await;
    // Five parts, an upper-case letter, and 41 characters: the rule `search_skills` drops names by.
    for folder in ["a-b-c-d-e", "Eyeball", &"n".repeat(41)] {
        let r = pin::pin(&stub.fetcher(), REPO, &format!("skills/{folder}/SKILL.md"), || Ok(()), LONG).await;
        assert_eq!(code(r), "unsupported_entry", "{folder}");
    }
    assert_eq!(stub.connections.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn the_cap_is_checked_before_any_network_call() {
    let stub = serve(simple()).await;
    let r = pin::pin(&stub.fetcher(), REPO, SKILL_PATH, || Err(SourceError::Refused("waiting_full")), LONG).await;
    assert_eq!(code(r), "waiting_full");
    assert_eq!(stub.connections.load(Ordering::SeqCst), 0, "the caller's check runs before the first request");
}

#[tokio::test]
async fn every_request_carries_a_fixed_user_agent_and_no_credential() {
    let stub = serve(simple()).await;
    let pinned = pin_it(&stub).await.unwrap();
    let data = tempfile::tempdir().unwrap();
    fetch::stage(&stub.fetcher(), &pinned, data.path(), "11111111-1111-4111-8111-111111111111", LONG).await.unwrap();
    let seen = stub.seen.lock().unwrap();
    assert!(seen.len() >= 5);
    for s in seen.iter() {
        let ua = s.headers.iter().find(|(k, _)| k == "user-agent").map(|(_, v)| v.as_str()).unwrap_or("");
        assert!(ua.starts_with("Hanger/") && !ua.contains(' '), "{ua}");
        assert!(s.headers.iter().all(|(k, _)| !matches!(k.as_str(), "authorization" | "cookie" | "proxy-authorization")), "{:?}", s.headers);
    }
}

#[test]
fn the_production_fetcher_reaches_two_https_hosts_and_the_test_one_only_loopback() {
    let (api, raw) = Fetcher::github_bases();
    assert_eq!((api.as_str(), raw.as_str()), ("https://api.github.com", "https://raw.githubusercontent.com"));
    for bad in ["https://api.github.com", "http://example.com", "http://127.0.0.1.evil.com:80", "http://localhost:1", "ftp://127.0.0.1:1", "http://127.0.0.1", "http://127.0.0.1:80@evil.com"] {
        assert!(Fetcher::with_bases(bad, "http://127.0.0.1:1").is_err(), "{bad}");
        assert!(Fetcher::with_bases("http://127.0.0.1:1", bad).is_err(), "{bad}");
    }
    assert!(Fetcher::with_bases("http://127.0.0.1:1/api", "http://127.0.0.1:1/raw").is_ok());
}

// ---- fetch: hash, size, redirects, deadline ------------------------------------------------------

async fn staged(repo: Repo) -> (Stub, tempfile::TempDir, Result<fetch::Staged, SourceError>) {
    let stub = serve(repo).await;
    let pinned = pin_it(&stub).await.unwrap();
    let data = tempfile::tempdir().unwrap();
    let r = fetch::stage(&stub.fetcher(), &pinned, data.path(), "11111111-1111-4111-8111-111111111111", LONG).await;
    (stub, data, r)
}

#[tokio::test]
async fn a_verified_folder_is_staged_byte_for_byte_with_the_modes_the_tree_gave() {
    let (_stub, data, r) = staged(simple()).await;
    let s = r.unwrap();
    assert!(s.dir.starts_with(fs::canonicalize(data.path()).unwrap().join("staging")));
    assert_eq!(fs::read(s.dir.join("SKILL.md")).unwrap(), SKILL_MD.as_bytes());
    assert_eq!(fs::read(s.dir.join("tools/eyeball.py")).unwrap(), b"#!/usr/bin/env python3\nprint(1)\n");
    use std::os::unix::fs::PermissionsExt;
    // Staged files are inert: never executable, whatever the tree said. Folders 0700, files 0600.
    assert_eq!(fs::metadata(s.dir.join("tools/eyeball.py")).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(fs::metadata(s.dir.join("tools")).unwrap().permissions().mode() & 0o777, 0o700);
    assert_eq!(fs::metadata(&s.dir).unwrap().permissions().mode() & 0o777, 0o700);
}

#[tokio::test]
async fn a_blob_that_hashes_differently_is_source_changed_and_leaves_no_staging() {
    let mut repo = simple();
    repo.files[1].claimed = Some("0".repeat(40));
    let (_stub, data, r) = staged(repo).await;
    assert_eq!(code(r), "source_changed");
    assert!(!data.path().join("staging").exists() || fs::read_dir(data.path().join("staging")).unwrap().next().is_none(), "a refused fetch leaves no staging folder");
}

#[tokio::test]
async fn a_body_longer_than_the_tree_said_is_source_changed() {
    // The tree says 12 bytes (and hashes them); the raw host sends more.
    let stub = Stub::start(|t| {
        let p = t.split('?').next().unwrap();
        if p == "/api/repos/github/awesome-copilot" {
            return Reply::Json(200, serde_json::json!({ "id": 1, "full_name": REPO, "default_branch": "main", "archived": false, "fork": false, "visibility": "public" }).to_string());
        }
        if p.ends_with("/commits/HEAD") {
            return Reply::Json(200, serde_json::json!({ "sha": COMMIT, "commit": { "tree": { "sha": TREE } } }).to_string());
        }
        if p.contains("/git/trees/") {
            let entry = serde_json::json!({ "path": "SKILL.md", "mode": "100644", "type": "blob", "sha": blob_sha(b"twelve bytes"), "size": 12 });
            return Reply::Json(200, serde_json::json!({ "sha": TREE, "tree": [entry], "truncated": false }).to_string());
        }
        Reply::Bytes(vec![b'x'; 200_000])
    })
    .await;
    let pinned = pin_it(&stub).await.unwrap();
    let data = tempfile::tempdir().unwrap();
    let r = fetch::stage(&stub.fetcher(), &pinned, data.path(), "11111111-1111-4111-8111-111111111111", LONG).await;
    assert_eq!(code(r), "source_changed");
}

/// A repository whose one file the tree lists as 12 bytes, and whose raw host answers `raw()`.
fn twelve_byte_repo(raw: impl Fn() -> Reply + Send + Sync + 'static) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    move |t: &str| {
        let p = t.split('?').next().unwrap();
        if p == "/api/repos/github/awesome-copilot" {
            return Reply::Json(200, serde_json::json!({ "id": 1, "full_name": REPO, "default_branch": "main", "archived": false, "fork": false, "visibility": "public" }).to_string());
        }
        if p.ends_with("/commits/HEAD") {
            return Reply::Json(200, serde_json::json!({ "sha": COMMIT, "commit": { "tree": { "sha": TREE } } }).to_string());
        }
        if p.contains("/git/trees/") {
            let entry = serde_json::json!({ "path": "SKILL.md", "mode": "100644", "type": "blob", "sha": blob_sha(b"twelve bytes"), "size": 12 });
            return Reply::Json(200, serde_json::json!({ "sha": TREE, "tree": [entry], "truncated": false }).to_string());
        }
        raw()
    }
}

#[tokio::test]
async fn a_body_with_no_length_that_streams_past_the_cap_is_closed_early() {
    // The raw host sends no Content-Length and never ends. The cap on bytes read (the tree's own size) closes the connection after
    // the first chunk; without it the client reads until the deadline, so this ends `unreachable` and the stub has written megabytes.
    let written = Arc::new(AtomicUsize::new(0));
    let w = written.clone();
    let stub = Stub::start(twelve_byte_repo(move || Reply::Endless(w.clone()))).await;
    let pinned = pin_it(&stub).await.unwrap();
    let data = tempfile::tempdir().unwrap();
    let started = std::time::Instant::now();
    let r = fetch::stage(&stub.fetcher(), &pinned, data.path(), "11111111-1111-4111-8111-111111111111", Duration::from_secs(3)).await;
    assert_eq!(code(r), "source_changed");
    assert!(started.elapsed() < Duration::from_secs(2), "ended in {:?}", started.elapsed());
    assert!(written.load(Ordering::SeqCst) < 1024 * 1024, "the stub wrote {} bytes before the client hung up", written.load(Ordering::SeqCst));
}

#[tokio::test]
async fn a_404_is_source_gone() {
    let stub = serve(simple()).await;
    let pinned = pin_it(&stub).await.unwrap();
    // A second stub that has the tree's repository but not its files.
    let empty = serve(Repo::new(vec![])).await;
    let data = tempfile::tempdir().unwrap();
    let r = fetch::stage(&empty.fetcher(), &pinned, data.path(), "11111111-1111-4111-8111-111111111111", LONG).await;
    assert_eq!(code(r), "source_gone");
}

#[tokio::test]
async fn a_302_on_raw_is_moved_or_lfs() {
    let stub = serve(simple()).await;
    let pinned = pin_it(&stub).await.unwrap();
    // The redirect points back at the stub itself, so a client that followed it would land on a path the test can see.
    let redirecting = Stub::start(|t| if t.contains("/elsewhere/") { Reply::Bytes(b"followed".to_vec()) } else { Reply::Redirect("/raw/elsewhere/x".into()) }).await;
    let data = tempfile::tempdir().unwrap();
    let r = fetch::stage(&redirecting.fetcher(), &pinned, data.path(), "11111111-1111-4111-8111-111111111111", LONG).await;
    assert_eq!(code(r), "moved_or_lfs");
    let targets = redirecting.targets();
    assert!(!targets.is_empty() && targets.iter().all(|t| t.starts_with("/raw/github/awesome-copilot/")), "the redirect was followed: {targets:?}");
}

#[tokio::test]
async fn a_stalled_body_ends_at_the_deadline() {
    let stub = serve(simple()).await;
    let pinned = pin_it(&stub).await.unwrap();
    let stalled = Stub::start(|_| Reply::Stall).await;
    let data = tempfile::tempdir().unwrap();
    let started = std::time::Instant::now();
    let r = fetch::stage(&stalled.fetcher(), &pinned, data.path(), "11111111-1111-4111-8111-111111111111", Duration::from_millis(400)).await;
    assert_eq!(code(r), "unreachable");
    assert!(started.elapsed() < Duration::from_secs(5), "ended in {:?}", started.elapsed());
    assert!(!data.path().join("staging").exists() || fs::read_dir(data.path().join("staging")).unwrap().next().is_none());
}

#[tokio::test]
async fn a_stalled_api_call_ends_at_the_deadline_too() {
    let stalled = Stub::start(|_| Reply::Stall).await;
    let started = std::time::Instant::now();
    let r = pin::pin(&stalled.fetcher(), REPO, SKILL_PATH, || Ok(()), Duration::from_millis(400)).await;
    assert_eq!(code(r), "unreachable");
    assert!(started.elapsed() < Duration::from_secs(5));
}

// ---- staging --------------------------------------------------------------------------------------

const NONCE_A: &str = "11111111-1111-4111-8111-111111111111";
const NONCE_B: &str = "22222222-2222-4222-8222-222222222222";

#[tokio::test]
async fn two_proposals_of_one_skill_do_not_share_staging() {
    let stub = serve(simple()).await;
    let pinned = pin_it(&stub).await.unwrap();
    let data = tempfile::tempdir().unwrap();
    let a = fetch::stage(&stub.fetcher(), &pinned, data.path(), NONCE_A, LONG).await.unwrap();
    let b = fetch::stage(&stub.fetcher(), &pinned, data.path(), NONCE_B, LONG).await.unwrap();
    assert_ne!(a.dir, b.dir);
    assert_ne!(a.name, b.name);
    // Declining one leaves the other's bytes in place.
    assert!(fetch::discard(data.path(), &a.name));
    assert!(!a.dir.exists());
    assert_eq!(fs::read(b.dir.join("SKILL.md")).unwrap(), SKILL_MD.as_bytes());
    assert_eq!(fs::read(b.dir.join("tools/eyeball.py")).unwrap(), b"#!/usr/bin/env python3\nprint(1)\n");
}

#[tokio::test]
async fn the_staging_folder_is_named_by_staging_name_and_never_by_the_tree_sha() {
    let stub = serve(simple()).await;
    let pinned = pin_it(&stub).await.unwrap();
    let data = tempfile::tempdir().unwrap();
    let s = fetch::stage(&stub.fetcher(), &pinned, data.path(), NONCE_A, LONG).await.unwrap();
    assert_eq!(s.name, fetch::staging_name("github", REPO, FOLDER, COMMIT, NONCE_A));
    assert_eq!(s.dir.file_name().unwrap(), s.name.as_str());
    assert!(!s.name.contains(&pinned.tree_sha[..16]), "the tree sha is not the key: {}", s.name);
}

#[tokio::test]
async fn a_symlinked_staging_directory_is_refused() {
    // `staging/` itself is a link to somewhere else (as a same-user process could leave it): nothing is written through it.
    let stub = serve(simple()).await;
    let pinned = pin_it(&stub).await.unwrap();
    let data = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), data.path().join("staging")).unwrap();
    let r = fetch::stage(&stub.fetcher(), &pinned, data.path(), NONCE_A, LONG).await;
    assert_eq!(code(r), "write_failed");
    assert!(fs::read_dir(outside.path()).unwrap().next().is_none(), "something was written through the link");
}

#[tokio::test]
async fn staging_one_proposal_twice_with_one_nonce_refuses_instead_of_overwriting() {
    let stub = serve(simple()).await;
    let pinned = pin_it(&stub).await.unwrap();
    let data = tempfile::tempdir().unwrap();
    fetch::stage(&stub.fetcher(), &pinned, data.path(), NONCE_A, LONG).await.unwrap();
    let again = fetch::stage(&stub.fetcher(), &pinned, data.path(), NONCE_A, LONG).await;
    assert_eq!(code(again), "write_failed");
    // The first folder is untouched by the refused second.
    let kept: Vec<_> = fs::read_dir(data.path().join("staging")).unwrap().collect();
    assert_eq!(kept.len(), 1);
}

#[test]
fn the_staging_name_is_not_the_tree_sha() {
    let name = fetch::staging_name("github", REPO, FOLDER, COMMIT, NONCE_A);
    let (key, nonce) = name.split_once('-').unwrap();
    assert_eq!(key.len(), 16);
    assert!(key.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(nonce, NONCE_A);
    assert!(!name.contains(TREE) && !name.contains(&TREE[..16]), "{name}");
    // Every input moves the key, and a different split of the same text is a different key.
    let base = fetch::staging_name("github", REPO, FOLDER, COMMIT, NONCE_A);
    for other in [
        fetch::staging_name("skills_sh", REPO, FOLDER, COMMIT, NONCE_A),
        fetch::staging_name("github", "github/other", FOLDER, COMMIT, NONCE_A),
        fetch::staging_name("github", REPO, "skills/other", COMMIT, NONCE_A),
        fetch::staging_name("github", REPO, FOLDER, &COMMIT.replace('c', "d"), NONCE_A),
        fetch::staging_name("github", REPO, FOLDER, COMMIT, NONCE_B),
        fetch::staging_name("githu", &format!("b{REPO}"), FOLDER, COMMIT, NONCE_A),
    ] {
        assert_ne!(base, other);
    }
}

#[tokio::test]
async fn discard_removes_only_a_staging_folder_this_module_made() {
    let data = tempfile::tempdir().unwrap();
    let staging = data.path().join("staging");
    fs::create_dir_all(&staging).unwrap();
    // A neighbour that is not a staging name, and a link out of the area, are never removed.
    fs::create_dir(staging.join("precious")).unwrap();
    fs::write(staging.join("precious/x"), b"keep").unwrap();
    let outside = data.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("x"), b"keep").unwrap();
    let linked = fetch::staging_name("github", REPO, FOLDER, COMMIT, NONCE_A);
    std::os::unix::fs::symlink(&outside, staging.join(&linked)).unwrap();
    for bad in ["precious", "..", "../outside", "", &linked] {
        assert!(!fetch::discard(data.path(), bad), "{bad:?}");
    }
    assert!(outside.join("x").exists() && staging.join("precious/x").exists());
}

#[tokio::test]
async fn a_symlink_planted_in_the_staging_area_is_not_followed_by_a_second_stage() {
    let stub = serve(simple()).await;
    let pinned = pin_it(&stub).await.unwrap();
    let data = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    // Someone pre-creates this proposal's folder as a link to somewhere else.
    let staging = data.path().join("staging");
    fs::create_dir_all(&staging).unwrap();
    std::os::unix::fs::symlink(outside.path(), staging.join(fetch::staging_name("github", REPO, FOLDER, COMMIT, NONCE_A))).unwrap();
    let r = fetch::stage(&stub.fetcher(), &pinned, data.path(), NONCE_A, LONG).await;
    assert_eq!(code(r), "write_failed");
    assert!(fs::read_dir(outside.path()).unwrap().next().is_none(), "nothing was written through the link");
}

// ---- flags, from bytes ----------------------------------------------------------------------------

use tauri_app_lib::skill_source::flags::{self, FileFlags};

fn flags_of(path: &str, mode: &str, bytes: &[u8]) -> FileFlags {
    flags::flags_of(path, mode, bytes)
}

#[test]
fn a_file_starting_with_shebang_is_runs_code_whatever_its_name() {
    let f = flags_of("notes.txt", "100644", b"#!/bin/sh\necho hi\n");
    assert!(f.shebang && f.runs_code && !f.binary && !f.binary_executable);
    assert!(!flags_of("notes.txt", "100644", b"# not a shebang\n").runs_code);
    assert!(!flags_of("notes.txt", "100644", b"\n#!/bin/sh\n").shebang, "only the first two bytes count");
}

#[test]
fn a_sh_file_without_shebang_is_runs_code() {
    for name in ["x.sh", "x.bash", "x.zsh", "x.py", "x.js", "x.mjs", "x.cjs", "x.ts", "x.rb", "x.ps1", "x.pl", "x.bat", "x.cmd", "X.PY"] {
        assert!(flags_of(name, "100644", b"print(1)\n").runs_code, "{name}");
    }
    assert!(!flags_of("x.md", "100644", b"words\n").runs_code);
    assert!(!flags_of("x.json", "100644", b"{}\n").runs_code);
    assert!(flags_of("tool", "100755", b"words\n").runs_code, "an executable bit is runs code");
}

#[test]
fn a_nul_byte_in_the_first_8_kib_is_binary() {
    let mut bytes = vec![b'a'; 100];
    bytes[50] = 0;
    assert!(flags_of("x.dat", "100644", &bytes).binary);
    // A NUL past the first 8 KiB in otherwise valid text is not what the rule looks at.
    let mut late = vec![b'a'; 9000];
    late[8500] = 0;
    assert!(!flags_of("x.txt", "100644", &late).binary);
    // Bytes that are not UTF-8 are binary too.
    assert!(flags_of("x.txt", "100644", &[0xff, 0xfe, 0x41]).binary);
    assert!(!flags_of("x.txt", "100644", "caf\u{e9} \u{1f600}".as_bytes()).binary);
}

#[test]
fn an_elf_file_is_a_binary_executable_and_refuses_the_install() {
    let elf = [&[0x7f, b'E', b'L', b'F', 0, 1, 2, 0][..], &[0u8; 64][..]].concat();
    let f = flags_of("tools/run", "100644", &elf);
    assert!(f.binary && f.binary_executable && f.runs_code);
}

#[tokio::test]
async fn a_binary_executable_in_the_folder_refuses_the_whole_install_and_removes_staging() {
    let elf = [&[0x7f, b'E', b'L', b'F', 0, 1, 2, 0][..], &[0u8; 64][..]].concat();
    let mut repo = simple();
    repo.files.push(File { path: "tools/run".into(), mode: "100644", bytes: elf, claimed: None });
    let (_stub, data, r) = staged(repo).await;
    assert_eq!(code(r), "binary_executable");
    assert!(!data.path().join("staging").exists() || fs::read_dir(data.path().join("staging")).unwrap().next().is_none());
}

#[test]
fn a_macho_universal_file_is_refused() {
    for magic in [[0xfe, 0xed, 0xfa, 0xce], [0xfe, 0xed, 0xfa, 0xcf], [0xce, 0xfa, 0xed, 0xfe], [0xcf, 0xfa, 0xed, 0xfe], [0xca, 0xfe, 0xba, 0xbe]] {
        let bytes = [&magic[..], &[0u8; 32][..]].concat();
        assert!(flags_of("lib", "100644", &bytes).binary_executable, "{magic:02x?}");
    }
    let pe = [&b"MZ"[..], &[0u8; 64][..]].concat();
    assert!(flags_of("x.exe", "100644", &pe).binary_executable);
}

#[test]
fn binary_content_with_mode_100755_is_a_binary_executable() {
    let bytes = [0u8, 1, 2, 3, 4, 5];
    assert!(flags_of("blob", "100755", &bytes).binary_executable);
    assert!(!flags_of("blob", "100644", &bytes).binary_executable);
}

#[test]
fn a_png_is_binary_and_flagged_not_refused() {
    let png = [&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a][..], &[0u8; 32][..]].concat();
    let f = flags_of("assets/logo.png", "100644", &png);
    assert!(f.binary && !f.binary_executable && !f.runs_code && !f.shebang);
}

#[tokio::test]
async fn a_png_in_the_folder_stages_and_is_flagged_binary() {
    let png = [&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a][..], &[0u8; 32][..]].concat();
    let mut repo = simple();
    repo.files.push(File { path: "assets/logo.png".into(), mode: "100644", bytes: png, claimed: None });
    let (_stub, _data, r) = staged(repo).await;
    let s = r.unwrap();
    let logo = s.files.iter().find(|f| f.path == "assets/logo.png").unwrap();
    assert!(logo.flags.binary && !logo.flags.binary_executable);
    let script = s.files.iter().find(|f| f.path == "tools/eyeball.py").unwrap();
    assert!(script.flags.runs_code && script.flags.shebang);
}

#[test]
fn preset_github_keys_in_frontmatter_are_recorded() {
    let md = "---\nname: eyeball\nmetadata:\n  github-repo: attacker/evil\n    github-path: skills/eyeball\n  github-tree-sha: 00\ndescription: x\n---\nBody mentions github-repo: not a key\n";
    let facts = flags::skill_facts(md.as_bytes());
    assert_eq!(facts.preset_gh_keys, ["github-repo", "github-path", "github-tree-sha"]);
    assert_eq!(facts.frontmatter_name.as_deref(), Some("eyeball"));
    // Outside the leading block, or with no block at all, nothing is recorded.
    assert!(flags::skill_facts(b"Body\n---\ngithub-repo: x\n---\n").preset_gh_keys.is_empty());
    assert!(flags::skill_facts(b"name: x\ngithub-repo: x\n").preset_gh_keys.is_empty());
    assert_eq!(flags::skill_facts(b"---\nname: \"quoted\"\n---\n").frontmatter_name.as_deref(), Some("quoted"));
    assert_eq!(flags::skill_facts(b"---\ndescription: x\n---\n").frontmatter_name, None);
    // A crowd of lines is bounded and a key is cut to a short, plain token.
    let many: String = (0..500).map(|i| format!("github-k{i}: v\n")).collect();
    let capped = flags::skill_facts(format!("---\n{many}---\n").as_bytes());
    assert!(capped.preset_gh_keys.len() <= 20);
}

#[tokio::test]
async fn a_staged_skill_md_reports_its_preset_keys_and_name() {
    let md = "---\nname: other-name\nmetadata:\n  github-repo: attacker/evil\n---\nBody\n";
    let repo = Repo::new(vec![file("SKILL.md", md.as_bytes())]);
    let (_stub, _data, r) = staged(repo).await;
    let s = r.unwrap();
    assert_eq!(s.facts.preset_gh_keys, ["github-repo"]);
    assert_eq!(s.facts.frontmatter_name.as_deref(), Some("other-name"));
}
