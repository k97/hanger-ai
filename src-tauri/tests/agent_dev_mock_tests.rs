//! `scripts/dev-mock-provider.mjs`, the stand-in a screenshot run points
//! `HANGER_AI_MOCK_PROVIDER` at, driven by the app's own code: `models::list_models`
//! for each provider's model list, and `runner::drive` (the real wires, a real
//! `McpChild`) for a question that reaches an answer and one that is refused. A
//! request with no key must come back as a 401 that each wire reads as
//! `authentication_failed`. This is what proves the script speaks the shapes
//! `agent/wire/*.rs` parse; the fixtures there are the source of those shapes.
//!
//! The script runs under `node` or `bun`, whichever is on PATH; with neither, the
//! tests print why and return. The child gets a cleared environment (no `CLAUDE*`
//! variable reaches it). Keys are made-up strings in a `MemoryStore`.

use std::collections::BTreeSet;
use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::json;
use tauri_app_lib::agent::answer::{validate, with_leading_text, Block};
use tauri_app_lib::agent::event::{AgentEvent, Outcome};
use tauri_app_lib::agent::keystore::{KeyStore, MemoryStore, Provider, SecretKey};
use tauri_app_lib::agent::mcp_client::McpChild;
use tauri_app_lib::agent::models::{default_model, list_models};
use tauri_app_lib::agent::runner::{drive, system_prompt, Caps, PriorTurn, RunResult};
use tauri_app_lib::agent::wire::{http_client, wire};
use tauri_app_lib::engine_status::stream::CancelToken;
use tauri_app_lib::mcp_server::agent::{scope_path, Scope};
use tauri_app_lib::mcp_server::places::{data_dir_for, server_places_at};
use tauri_app_lib::preferences::{PreferencesStore, LAST_SCAN_KEY};

const BUILT: &str = env!("CARGO_BIN_EXE_tauri-app");
const RUN: &str = "0a1b2c3d-0000-4000-8000-000000000012";
const SENTINEL: &str = "test-sentinel-key-0012";
const PATH_ENV: &str = "/usr/bin:/bin";

// ---- the script as a child ------------------------------------------------------------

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

/// The first of `node` and `bun` on PATH.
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
    let child = Command::new(runtime)
        .arg(script)
        .arg(port.to_string())
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the runtime started");
    let mut script = Script { child, base: format!("http://127.0.0.1:{port}") };
    let deadline = Instant::now() + Duration::from_secs(20);
    while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(script.child.try_wait().unwrap().is_none(), "the script exited before it listened");
        assert!(Instant::now() < deadline, "the script never listened on {port}");
        std::thread::sleep(Duration::from_millis(50));
    }
    Some(script)
}

// ---- Hanger's own MCP child (the built binary, one finished scan) -------------------------

struct Fixture {
    _dir: tempfile::TempDir,
    exe: PathBuf,
    home: PathBuf,
}

fn fixture() -> Fixture {
    let dir = tempfile::Builder::new().prefix("hanger-devmock-").tempdir().unwrap();
    let root = fs::canonicalize(dir.path()).unwrap();
    let home = root.join("home");
    fs::create_dir_all(home.join(".codex")).unwrap();
    fs::write(home.join(".codex/config.toml"), "[mcp_servers.github]\ncommand = \"x\"\n").unwrap();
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

/// One run of `question` on `provider` against the script, with the model the script's own list defaults to.
async fn ask(script: &Script, provider: Provider, question: &str) -> Ran {
    ask_after(script, provider, question, &[]).await
}

async fn ask_after(script: &Script, provider: Provider, question: &str, prior: &[PriorTurn]) -> Ran {
    ask_with(script, provider, question, prior, &Caps::default()).await
}

async fn ask_with(script: &Script, provider: Provider, question: &str, prior: &[PriorTurn], caps: &Caps) -> Ran {
    let fx = fixture();
    let cancel = CancelToken::new();
    let mut child = McpChild::start(&fx.exe, RUN, &fx.home, PATH_ENV, &cancel).await.unwrap();
    let listed = list_models(provider, &script.base, &key()).await.expect("the script lists models");
    let model = default_model(provider, &listed).expect("the list has a model Hanger would pick");
    let mut events = Vec::new();
    let result = drive(wire(provider), &script.base, &model, &key(), &mut child, &system_prompt(false), question, prior, caps, &cancel, &mut |e| events.push(e)).await;
    Ran { result, events }
}

// ---- what the script must do ---------------------------------------------------------------

#[tokio::test]
async fn a_question_reaches_an_answer_on_every_provider() {
    let Some(script) = start() else { return };
    for provider in Provider::ALL {
        let ran = ask(&script, provider, "Which engines are on this Mac?").await;
        assert_eq!(ran.result.outcome, Outcome::Answered, "{provider:?}");
        // One tool call, `list_engines`, then `submit_answer` on the second request.
        assert_eq!(ran.events, [AgentEvent::ToolCalled { tool: "list_engines".into(), detail: None }], "{provider:?}");
        assert_eq!(ran.result.turns, 2, "{provider:?}");
        let scope = Scope { machine: true, engine_ids: BTreeSet::new(), asset_ids: BTreeSet::new() };
        let answer = validate(ran.result.answer_raw.as_ref().expect("an answer"), &scope, &[]).expect("the answer validates");
        assert_eq!(answer.blocks, [Block::Text { text: "This is a mock answer. Earlier turns seen: 0.".into() }], "{provider:?}");
    }
}

/// A Gemini run that streams asks for `:streamGenerateContent`. The script has no event stream to give back, and a 2xx reply
/// that is not `text/event-stream` is read whole, so the dev app on the mock still answers once Gemini streams in production
/// (it shows no preview there; the mock does not stream).
#[tokio::test]
async fn a_streaming_gemini_run_gets_an_answer_from_the_script_read_whole() {
    let Some(script) = start() else { return };
    let ran = ask_with(&script, Provider::Gemini, "Which engines are on this Mac?", &[], &Caps { stream: true, ..Caps::default() }).await;
    assert_eq!(ran.result.outcome, Outcome::Answered);
    assert_eq!(ran.result.turns, 2);
    assert!(!ran.events.iter().any(|e| matches!(e, AgentEvent::TextDelta { .. })), "the script sends no stream, so there is no preview");
}

/// The answer says how many earlier turns the request carried, counted in each provider's own history shape.
/// The tool result of the run's own first turn is a user entry in Anthropic and Gemini and is not a turn.
#[tokio::test]
async fn the_answer_counts_the_earlier_turns_it_was_sent() {
    let Some(script) = start() else { return };
    let prior = [
        PriorTurn { question: "one".into(), answer: "first".into() },
        PriorTurn { question: "two".into(), answer: "second".into() },
    ];
    for provider in Provider::ALL {
        for (sent, want) in [(&prior[..], 2), (&prior[..1], 1)] {
            let ran = ask_after(&script, provider, "and then?", sent).await;
            assert_eq!(ran.result.outcome, Outcome::Answered, "{provider:?}");
            let scope = Scope { machine: true, engine_ids: BTreeSet::new(), asset_ids: BTreeSet::new() };
            let answer = validate(ran.result.answer_raw.as_ref().expect("an answer"), &scope, &[]).expect("the answer validates");
            assert_eq!(answer.blocks, [Block::Text { text: format!("This is a mock answer. Earlier turns seen: {want}.") }], "{provider:?}");
        }
    }
}

/// "contract": the final reply is prose and a references-only `submit_answer`: the defined fallback, where the prose leads the answer.
#[tokio::test]
async fn a_contract_question_gets_prose_and_a_references_only_call_on_every_provider() {
    let Some(script) = start() else { return };
    for provider in Provider::ALL {
        let ran = ask(&script, provider, "Which engines are on this Mac? contract").await;
        assert_eq!(ran.result.outcome, Outcome::Answered, "{provider:?}");
        assert_eq!((ran.result.turns, ran.events.len()), (2, 1), "{provider:?}");
        assert_eq!(ran.result.answer_raw, Some(json!({"blocks": [{"kind": "engine", "engine_id": "codex"}]})), "{provider:?}");
        let prose = "This is a mock answer. Earlier turns seen: 0.";
        assert_eq!(ran.result.answer_text.as_deref(), Some(prose), "{provider:?}");
        let scope = Scope { machine: true, engine_ids: BTreeSet::new(), asset_ids: BTreeSet::new() };
        let raw = with_leading_text(ran.result.answer_raw.as_ref().unwrap(), ran.result.answer_text.as_deref());
        let answer = validate(&raw, &scope, &[]).expect("the answer validates");
        assert_eq!(answer.blocks, [Block::Text { text: prose.into() }, Block::Engine { engine_id: "codex".into() }], "{provider:?}");
    }
}

/// "nudge": the second reply is prose with no call, so Hanger nudges, and the third carries prose and the call.
#[tokio::test]
async fn a_nudge_question_is_nudged_once_then_answers_in_one_reply_on_every_provider() {
    let Some(script) = start() else { return };
    for provider in Provider::ALL {
        let ran = ask(&script, provider, "Which engines are on this Mac? nudge").await;
        assert_eq!(ran.result.outcome, Outcome::Answered, "{provider:?}");
        assert_eq!(ran.result.turns, 3, "{provider:?}");
        let prose = ran.result.answer_text.as_deref().unwrap_or_default();
        assert!(prose.starts_with("This is a mock answer."), "{provider:?}: {prose}");
        assert!(!prose.contains("Let me check"), "{provider:?}: the narration was carried");
    }
}

#[tokio::test]
async fn a_question_that_says_refuse_is_refused_on_every_provider() {
    let Some(script) = start() else { return };
    for provider in Provider::ALL {
        let ran = ask(&script, provider, "Please refuse this one.").await;
        assert_eq!(ran.result.outcome, Outcome::Failed { code: "refused".into(), detail: None }, "{provider:?}");
        assert!(ran.events.is_empty(), "{provider:?}: a refusal calls no tool");
        assert_eq!(ran.result.answer_raw, None, "{provider:?}");
    }
}

/// Each provider's own listing, read by its own wire, and the default the app would store for it.
#[tokio::test]
async fn the_model_lists_hold_the_default_each_provider_picks() {
    let Some(script) = start() else { return };
    for (provider, want) in [(Provider::Anthropic, "haiku"), (Provider::OpenAi, "mini"), (Provider::Gemini, "flash")] {
        let listed = list_models(provider, &script.base, &key()).await.expect("a list");
        assert!(listed.len() >= 2, "{provider:?}: {listed:?}");
        let picked = default_model(provider, &listed).expect("a default");
        assert!(picked.contains(want) && picked.contains("mock"), "{provider:?}: {picked}");
    }
}

/// A request with no key, or an empty one, is a 401 in the provider's own error shape,
/// and the app's wire reads it as `authentication_failed`. `drive` cannot send this: a
/// `SecretKey` is never empty (`MemoryStore` refuses one), so the request is built here
/// and the reply goes through the wire's own `parse`.
#[tokio::test]
async fn a_request_with_no_key_is_a_401_each_wire_reads_as_authentication_failed() {
    let Some(script) = start() else { return };
    let client = http_client(Duration::from_secs(10)).unwrap();
    let cases = [
        (Provider::Anthropic, "POST", "/v1/messages", "x-api-key", "type"),
        (Provider::OpenAi, "POST", "/v1/responses", "authorization", "error"),
        (Provider::Gemini, "POST", "/v1beta/models/gemini-mock-flash:generateContent", "x-goog-api-key", "error"),
    ];
    for (provider, method, path, header, shape) in cases {
        for sent in [None, Some("")] {
            let mut req = client.request(method.parse().unwrap(), format!("{}{path}", script.base)).body(json!({}).to_string());
            if let Some(value) = sent {
                req = req.header(header, value);
            }
            let res = req.send().await.unwrap();
            let status = res.status().as_u16();
            let body = res.bytes().await.unwrap();
            assert_eq!(status, 401, "{provider:?} {sent:?}");
            let parsed: serde_json::Value = serde_json::from_slice(&body).unwrap();
            assert!(parsed.get(shape).is_some(), "{provider:?} {sent:?}: {parsed}");
            let failure = wire(provider).parse(status, &body).err().expect("a 401 is a failure");
            assert_eq!(failure.code(), "authentication_failed", "{provider:?} {sent:?}");
        }
    }
    // The model list says the same for a provider whose list has its own path.
    let gemini = client.get(format!("{}/v1beta/models?pageSize=1000", script.base)).send().await.unwrap();
    assert_eq!(gemini.status().as_u16(), 401);
}

// ---- skills mode (plan 2026-12-01 S1.5) -------------------------------------------------------------

/// "find a skill ...": the script calls `search_skills` with the word after `for`, and answers from what came back.
/// The search is the real GitHub adapter over a fake `gh` that prints the recorded `gh skill search pdf`.
mod skills {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use tauri_app_lib::agent::host_tools::HostTools;
    use tauri_app_lib::agent::runner::drive_with;
    use tauri_app_lib::skill_source::sources::Github;
    use tauri_app_lib::vendor_cli::Cli;

    const LINE: &str = "This question is about the whole machine.";

    /// A fake `gh` that prints the recording for `skill search`, and exits `auth_exit` for `auth status`.
    fn fake_gh(dir: &Path, auth_exit: i32) -> Cli {
        let recording = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/skill_sources/gh_search_pdf.json");
        let body = format!("#!/bin/sh\ncase \"$1 $2\" in\n\"skill --help\") exit 0;;\n\"auth status\") exit {auth_exit};;\n\"skill search\") cat \"{}\";;\nesac\n", recording.display());
        let program = dir.join("gh");
        fs::write(&program, body).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        Cli { program: Some(program), path_env: PATH_ENV.into() }
    }

    async fn ask_with_search(script: &Script, provider: Provider, question: &str, auth_exit: i32) -> Ran {
        let (fx, gh_dir) = (fixture(), tempfile::tempdir().unwrap());
        let cancel = CancelToken::new();
        let mut child = McpChild::start(&fx.exe, RUN, &fx.home, PATH_ENV, &cancel).await.unwrap();
        let listed = list_models(provider, &script.base, &key()).await.expect("the script lists models");
        let model = default_model(provider, &listed).expect("a default model");
        let mut host = HostTools::new(vec![Box::new(Github::new(fake_gh(gh_dir.path(), auth_exit)))], question, &[]);
        let asked = format!("{LINE}\n\n{question}");
        let mut events = Vec::new();
        let result = drive_with(wire(provider), &script.base, &model, &key(), &mut child, Some(&mut host), &system_prompt(false), &asked, &[], &Caps::default(), &cancel, &mut |e| events.push(e)).await;
        Ran { result, events }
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
    async fn a_find_a_skill_question_searches_with_the_persons_word_and_answers_from_the_recording() {
        let Some(script) = start() else { return };
        for provider in Provider::ALL {
            let ran = ask_with_search(&script, provider, "Find a skill for pdf", 0).await;
            assert_eq!(ran.result.outcome, Outcome::Answered, "{provider:?}");
            assert_eq!(ran.events, [AgentEvent::ToolCalled { tool: "search_skills".into(), detail: Some("pdf".into()) }], "{provider:?}");
            assert_eq!(ran.result.turns, 2, "{provider:?}");
            assert_eq!(said(&ran), "This is a mock answer. The search found 3 skills.", "{provider:?}");
        }
    }

    #[tokio::test]
    async fn the_script_says_so_when_gh_is_not_signed_in() {
        let Some(script) = start() else { return };
        for provider in Provider::ALL {
            let ran = ask_with_search(&script, provider, "Find a skill for pdf", 1).await;
            assert_eq!(ran.result.outcome, Outcome::Answered, "{provider:?}");
            assert_eq!(said(&ran), "This is a mock answer. Searching for skills wasn't available (not_signed_in).", "{provider:?}");
        }
    }

    /// The mode is for asking to find one. A question that only mentions skills still reads the engines.
    #[tokio::test]
    async fn a_question_that_only_mentions_skills_does_not_search() {
        let Some(script) = start() else { return };
        for provider in Provider::ALL {
            for question in ["Which skills are broken?", "Which engines read this skill?", "Is a skill missing for pdf?", "Find out which engines are on this Mac."] {
                let ran = ask_with_search(&script, provider, question, 0).await;
                assert_eq!(ran.events, [AgentEvent::ToolCalled { tool: "list_engines".into(), detail: None }], "{provider:?}: {question}");
            }
        }
    }
}

// ---- install mode (plan 2026-12-01 S2.2, the mock's propose step) ------------------------------------------

mod github_stub;

/// "find a skill ... and install it": the script searches, asks to install the `result_id` the search minted, and answers that
/// the proposal waits. The search is a fake source and GitHub a stub on 127.0.0.1; the run's own `HostTools` files the proposal.
mod install {
    use super::*;
    use crate::github_stub::{folder, found, plain, Fake, Stub};
    use tauri_app_lib::agent::host_tools::HostTools;
    use tauri_app_lib::agent::runner::drive_with;
    use tauri_app_lib::mcp_server::agent::Agent;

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
        let Some(script) = start() else { return };
        let it = ask_to_install(&script, Provider::Anthropic, "Find a skill for pdf files", folder()).await;
        assert_eq!(it.ran.events, [AgentEvent::ToolCalled { tool: "search_skills".into(), detail: Some("pdf".into()) }]);
        assert_eq!(it.proposals, 0);
    }
}
