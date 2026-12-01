//! A GitHub on 127.0.0.1 for the install tests (S2.2, S2.3): the API under `/api` and the raw host under
//! `/raw`, one skill folder of one repository. The replies are written by hand from the shapes recorded in
//! plan 3.4, as `skill_pin_tests.rs`'s are; no test reaches the network.
//!
//! A test file includes it with `mod github_stub;` and uses what it needs.
#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use sha1::{Digest, Sha1};
use tauri_app_lib::agent::host_tools::{HostTools, Reply as ToolReply};
use tauri_app_lib::mcp_server::agent::{scope_path, Agent, Scope};
use tauri_app_lib::mcp_server::places::{server_places_at, ServerPlaces};
use tauri_app_lib::preferences::{PreferencesStore, LAST_SCAN_KEY};
use tauri_app_lib::skill_source::fetch::Fetcher;
use tauri_app_lib::skill_source::{RawHit, SearchSource, Searching, SourceFailure};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

pub const COMMIT: &str = "c6c7ee0fccacd621aa968a4aa2a486caafe6e794";
pub const TREE: &str = "5555555555555555555555555555555555555555";
pub const REPO: &str = "owner1/skills";
pub const FOLDER: &str = "skills/pdf-tools";
pub const SKILL_PATH: &str = "skills/pdf-tools/SKILL.md";
pub const SKILL_MD: &str = "---\nname: pdf-tools\ndescription: Works with PDF files\n---\nUse the tools.\n";

pub fn blob_sha(bytes: &[u8]) -> String {
    let mut h = Sha1::new();
    h.update(format!("blob {}\0", bytes.len()).as_bytes());
    h.update(bytes);
    hex::encode(h.finalize())
}

#[derive(Clone)]
pub enum Reply {
    Json(u16, String),
    Bytes(Vec<u8>),
    Status(u16),
    /// Headers promise 100000 bytes; the body never arrives.
    Stall,
}

pub struct Stub {
    pub api: String,
    pub raw: String,
    pub targets: Arc<Mutex<Vec<String>>>,
    /// Every request's line and headers, as sent.
    pub heads: Arc<Mutex<Vec<String>>>,
    pub connections: Arc<AtomicUsize>,
}

impl Stub {
    pub async fn start(route: impl Fn(&str) -> Reply + Send + Sync + 'static) -> Stub {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let targets = Arc::new(Mutex::new(Vec::new()));
        let heads = Arc::new(Mutex::new(Vec::new()));
        let connections = Arc::new(AtomicUsize::new(0));
        let (log, raw_log, count, route) = (targets.clone(), heads.clone(), connections.clone(), Arc::new(route));
        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else { return };
                count.fetch_add(1, Ordering::SeqCst);
                let (log, raw_log, route) = (log.clone(), raw_log.clone(), route.clone());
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
                    let target = head.split("\r\n").next().unwrap_or("").split(' ').nth(1).unwrap_or("").to_string();
                    log.lock().unwrap().push(target.clone());
                    raw_log.lock().unwrap().push(head.clone());
                    let (status, extra, body): (u16, &str, Vec<u8>) = match route(&target) {
                        Reply::Json(s, j) => (s, "Content-Type: application/json\r\n", j.into_bytes()),
                        Reply::Bytes(b) => (200, "", b),
                        Reply::Status(s) => (s, "", Vec::new()),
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
        Stub { api: format!("{base}/api"), raw: format!("{base}/raw"), targets, heads, connections }
    }

    pub fn fetcher(&self) -> Fetcher {
        Fetcher::with_bases(&self.api, &self.raw).unwrap()
    }

    pub fn requests(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }
}

pub struct File {
    pub path: String,
    pub mode: &'static str,
    pub bytes: Vec<u8>,
}

pub fn file(path: &str, bytes: &[u8]) -> File {
    File { path: path.into(), mode: "100644", bytes: bytes.to_vec() }
}

/// The folder every test serves: `SKILL.md` and one script.
pub fn folder() -> Vec<File> {
    vec![file("SKILL.md", SKILL_MD.as_bytes()), File { path: "scripts/run.sh".into(), mode: "100755", bytes: b"#!/bin/sh\necho hi\n".to_vec() }]
}

/// The route for `REPO`'s `FOLDER`: the repository, `commits/HEAD`, the folder's tree and the raw files.
/// `raw_reply` lets a test change what a raw file answers.
pub fn route(files: Vec<File>, raw_reply: impl Fn(&str, Vec<u8>) -> Reply + Send + Sync + 'static) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    let by_path: HashMap<String, Vec<u8>> = files.iter().map(|f| (format!("/raw/{REPO}/{COMMIT}/{FOLDER}/{}", f.path), f.bytes.clone())).collect();
    let entries: Vec<serde_json::Value> = files
        .iter()
        .map(|f| serde_json::json!({ "path": f.path, "mode": f.mode, "type": "blob", "sha": blob_sha(&f.bytes), "size": f.bytes.len() }))
        .collect();
    let tree = serde_json::json!({ "sha": TREE, "tree": entries, "truncated": false }).to_string();
    move |target: &str| {
        let path = target.split('?').next().unwrap_or("");
        if path == format!("/api/repos/{REPO}") {
            return Reply::Json(200, serde_json::json!({ "id": 1234, "full_name": REPO, "default_branch": "main", "archived": false, "fork": false, "visibility": "public" }).to_string());
        }
        if path == format!("/api/repos/{REPO}/commits/HEAD") {
            return Reply::Json(200, serde_json::json!({ "sha": COMMIT }).to_string());
        }
        if path == format!("/api/repos/{REPO}/git/trees/{COMMIT}:{FOLDER}") && target.ends_with("?recursive=1") {
            return Reply::Json(200, tree.clone());
        }
        match by_path.get(path) {
            Some(bytes) => raw_reply(path, bytes.clone()),
            None => Reply::Status(404),
        }
    }
}

pub fn plain(files: Vec<File>) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    route(files, |_, bytes| Reply::Bytes(bytes))
}

pub const LONG: Duration = Duration::from_secs(30);

// ---- a run's host tools over a stub GitHub -------------------------------------------------------------------

pub const RUN: &str = "aa11";

pub struct Fake(pub Vec<RawHit>);

impl SearchSource for Fake {
    fn name(&self) -> &'static str {
        "github"
    }
    fn search<'a>(&'a self, _query: &'a str) -> Searching<'a> {
        Box::pin(async move { Ok::<_, SourceFailure>(self.0.clone()) })
    }
}

pub fn found() -> RawHit {
    RawHit { repo: REPO.into(), name: "pdf-tools".into(), path: SKILL_PATH.into(), description: "Works with PDF files, said a stranger".into(), stars: 9 }
}

pub struct World {
    pub _dir: tempfile::TempDir,
    pub home: PathBuf,
    pub places: ServerPlaces,
    pub stub: Stub,
    pub host: HostTools,
}

/// A home whose last scan has finished (unless `scanned` is false), a stub GitHub serving `files`, and a run's host
/// tools with the installer.
pub async fn world_with(route: impl Fn(&str) -> Reply + Send + Sync + 'static, scanned: bool) -> World {
    let dir = tempfile::tempdir().unwrap();
    let home = fs::canonicalize(dir.path()).unwrap().join("home");
    let places = server_places_at(&home, Path::new("/"));
    let store = PreferencesStore::new(&places.db_path).unwrap();
    if scanned {
        store.set_preference(LAST_SCAN_KEY, "1764230000000").unwrap();
    }
    let scope = Scope { machine: true, engine_ids: Default::default(), asset_ids: Default::default() };
    let at = scope_path(&places.agent_runs, RUN);
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(at, serde_json::to_vec(&scope).unwrap()).unwrap();
    let stub = Stub::start(route).await;
    let agent = Agent::open(&places.agent_runs, RUN).expect("the run opens");
    let host = HostTools::new(vec![Box::new(Fake(vec![found()]))], "find a skill for pdf files", &[]).with_installer(agent, places.clone(), stub.fetcher());
    World { _dir: dir, home, places, stub, host }
}

pub async fn world(files: Vec<File>) -> World {
    world_with(plain(files), true).await
}

impl World {
    /// The `result_id` of the one hit a search for `pdf` returns.
    pub async fn search(&mut self) -> String {
        let reply = self.host.call("search_skills", &json!({ "query": "pdf" })).await;
        assert!(!reply.is_error, "{}", reply.text);
        let v: Value = serde_json::from_str(&reply.text).unwrap();
        v["results"][0]["result_id"].as_str().unwrap().to_string()
    }

    pub async fn install(&mut self, id: &str) -> ToolReply {
        self.host.call("propose_install_skill", &json!({ "result_id": id })).await
    }

    pub fn proposal_files(&self) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = fs::read_dir(&self.places.proposals).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
        files.retain(|f| f.extension().is_some_and(|e| e == "json"));
        files.sort();
        files
    }

    pub fn staged(&self) -> Vec<String> {
        fs::read_dir(self.places.data_dir.join("staging")).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default()
    }
}

