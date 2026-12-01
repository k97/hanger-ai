//! The dev mock provider's install mode (plan 2026-12-01 S2.2, the mock's propose step): "find a skill ... and install it" makes
//! the script search, ask to install the `result_id` the search minted, and answer that the proposal waits. The search is a fake
//! source and GitHub a stub on 127.0.0.1; the run's own `HostTools` files the proposal. The script is `scripts/dev-mock-provider.mjs`
//! under `node` or `bun`; with neither these tests print why and return.
//!
//! Its own file, and its tests take turns: each starts the script on a port it picked by binding and releasing it, beside a GitHub
//! stub that binds its own, and two of them in one process (or beside the other mock tests) could hand one port to both. Two
//! gate runs failed that way, in whichever install test started second (`mcp_closed`, `the script lists models: "unreachable"`).

mod github_stub;

use std::collections::BTreeSet;
use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use github_stub::{folder, found, plain, Fake, Stub};
use tauri_app_lib::agent::answer::{validate, Block};
use tauri_app_lib::agent::event::{AgentEvent, Outcome};
use tauri_app_lib::agent::host_tools::HostTools;
use tauri_app_lib::agent::keystore::{KeyStore, MemoryStore, Provider, SecretKey};
use tauri_app_lib::agent::mcp_client::McpChild;
use tauri_app_lib::agent::models::{default_model, list_models};
use tauri_app_lib::agent::runner::{drive_with, system_prompt, Caps, RunResult};
use tauri_app_lib::agent::wire::wire;
use tauri_app_lib::engine_status::stream::CancelToken;
use tauri_app_lib::mcp_server::agent::{scope_path, Agent, Scope};
use tauri_app_lib::mcp_server::places::{data_dir_for, server_places_at};
use tauri_app_lib::preferences::{PreferencesStore, LAST_SCAN_KEY};

const BUILT: &str = env!("CARGO_BIN_EXE_tauri-app");
const RUN: &str = "0a1b2c3d-0000-4000-8000-000000000012";
const SENTINEL: &str = "test-sentinel-key-0012";
const PATH_ENV: &str = "/usr/bin:/bin";

/// One test at a time: see the header.
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct Script {
    child: Child,
    base: String,
}

impl Drop for Script {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn runtime() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    ["node", "bun"].iter().find_map(|name| std::env::split_paths(&path).map(|d| d.join(name)).find(|p| p.is_file()))
}

/// Starts the script on a free loopback port, or says why it did not and returns `None`.
fn start() -> Option<Script> {
    let Some(runtime) = runtime() else {
        eprintln!("skipped: neither node nor bun is on PATH, so scripts/dev-mock-provider.mjs cannot run");
        return None;
    };
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../scripts/dev-mock-provider.mjs");
    let child = Command::new(runtime).arg(script).arg(port.to_string()).env_clear().stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("the runtime started");
    let mut script = Script { child, base: format!("http://127.0.0.1:{port}") };
    let deadline = Instant::now() + Duration::from_secs(20);
    while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(script.child.try_wait().unwrap().is_none(), "the script exited before it listened");
        assert!(Instant::now() < deadline, "the script never listened on {port}");
        std::thread::sleep(Duration::from_millis(50));
    }
    Some(script)
}

struct Fixture {
    _dir: tempfile::TempDir,
    exe: PathBuf,
    home: PathBuf,
}

/// Hanger's own MCP child (the built binary) over one finished scan.
fn fixture() -> Fixture {
    let dir = tempfile::Builder::new().prefix("hanger-devmock-install-").tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    let home = root.join("home");
    fs::create_dir_all(&home).unwrap();
    let store = PreferencesStore::new(&data_dir_for(&home).join("hanger.db")).unwrap();
    store.set_preference(LAST_SCAN_KEY, "1764230000000").unwrap();
    let scope = Scope { machine: true, engine_ids: BTreeSet::new(), asset_ids: BTreeSet::new() };
    let path = scope_path(&server_places_at(&home, Path::new("/")).agent_runs, RUN);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, serde_json::to_vec(&scope).unwrap()).unwrap();
    let exe = root.join("hanger-agent-under-test");
    if fs::hard_link(BUILT, &exe).is_err() {
        fs::copy(BUILT, &exe).unwrap();
    }
    Fixture { _dir: dir, exe, home }
}

fn key() -> SecretKey {
    let s = MemoryStore::default();
    s.set(Provider::Anthropic, SENTINEL).unwrap();
    s.get(Provider::Anthropic).unwrap().unwrap()
}

struct Ran {
    result: RunResult,
    events: Vec<AgentEvent>,
}

struct Installed {
    ran: Ran,
    proposals: usize,
    staged: usize,
}

async fn ask_to_install(script: &Script, provider: Provider, question: &str, files: Vec<github_stub::File>) -> Installed {
    let fx = fixture();
    let places = server_places_at(&fx.home, Path::new("/"));
    let github = Stub::start(plain(files)).await;
    let cancel = CancelToken::new();
    let mut child = McpChild::start(&fx.exe, RUN, &fx.home, PATH_ENV, &cancel).await.unwrap();
    let listed = list_models(provider, &script.base, &key()).await.expect("the script lists models");
    let model = default_model(provider, &listed).expect("a default model");
    let agent = Agent::open(&places.agent_runs, RUN).expect("the run's scope is there");
    let mut host = HostTools::new(vec![Box::new(Fake(vec![found()]))], question, &[]).with_installer(agent, places.clone(), github.fetcher());
    let mut events = Vec::new();
    let result = drive_with(wire(provider), &script.base, &model, &key(), &mut child, Some(&mut host), &system_prompt(false), question, &[], &Caps::default(), &cancel, &mut |e| events.push(e)).await;
    let files_in = |dir: PathBuf| fs::read_dir(dir).map(|d| d.flatten().filter(|e| e.path().extension().is_none_or(|x| x == "json") || e.path().is_dir()).count()).unwrap_or(0);
    let proposals = fs::read_dir(&places.proposals).map(|d| d.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).count()).unwrap_or(0);
    Installed { ran: Ran { result, events }, proposals, staged: files_in(places.data_dir.join("staging")) }
}

fn said(ran: &Ran) -> String {
    let scope = Scope { machine: true, engine_ids: BTreeSet::new(), asset_ids: BTreeSet::new() };
    let answer = validate(ran.result.answer_raw.as_ref().expect("an answer"), &scope, &[]).expect("the answer validates");
    match &answer.blocks[0] {
        Block::Text { text } => text.clone(),
        other => panic!("not text: {other:?}"),
    }
}

#[tokio::test]
async fn a_find_and_install_question_files_the_proposal_and_says_it_waits() {
    let _turn = ONE_AT_A_TIME.lock().await;
    let Some(script) = start() else { return };
    for provider in Provider::ALL {
        let it = ask_to_install(&script, provider, "Find a skill for pdf files and install it", folder()).await;
        assert_eq!(it.ran.result.outcome, Outcome::Answered, "{provider:?}");
        assert_eq!(
            it.ran.events,
            [AgentEvent::ToolCalled { tool: "search_skills".into(), detail: Some("pdf".into()) }, AgentEvent::ToolCalled { tool: "propose_install_skill".into(), detail: None }],
            "{provider:?}"
        );
        assert_eq!(it.ran.result.turns, 3, "{provider:?}");
        assert_eq!((it.proposals, it.staged), (1, 1), "{provider:?}: one proposal waits and its bytes are staged");
        assert_eq!(said(&it.ran), "This is a mock answer. I asked to install it, and it is waiting for approval.", "{provider:?}");
    }
}

#[tokio::test]
async fn a_refused_install_is_answered_as_refused_and_files_nothing() {
    let _turn = ONE_AT_A_TIME.lock().await;
    let Some(script) = start() else { return };
    // A binary executable in the folder: the install is refused at proposal time.
    let mut files = folder();
    files.push(github_stub::File { path: "bin/tool".into(), mode: "100755", bytes: [&[0x7f, b'E', b'L', b'F', 0][..], &[0u8; 16]].concat() });
    for provider in Provider::ALL {
        let it = ask_to_install(&script, provider, "Find a skill for pdf files and install it", files_like(&files)).await;
        assert_eq!(said(&it.ran), "This is a mock answer. The install was refused.", "{provider:?}");
        assert_eq!((it.proposals, it.staged), (0, 0), "{provider:?}");
    }
}

fn files_like(files: &[github_stub::File]) -> Vec<github_stub::File> {
    files.iter().map(|f| github_stub::File { path: f.path.clone(), mode: f.mode, bytes: f.bytes.clone() }).collect()
}

/// The find-only mode is unchanged: it never proposes.
#[tokio::test]
async fn a_find_only_question_does_not_propose() {
    let _turn = ONE_AT_A_TIME.lock().await;
    let Some(script) = start() else { return };
    let it = ask_to_install(&script, Provider::Anthropic, "Find a skill for pdf files", folder()).await;
    assert_eq!(it.ran.events, [AgentEvent::ToolCalled { tool: "search_skills".into(), detail: Some("pdf".into()) }]);
    assert_eq!(it.proposals, 0);
}
