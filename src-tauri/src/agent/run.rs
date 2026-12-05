//! One agent run: the folder it gets, the scope it is asked about, the provider
//! and model it runs on, the MCP child it starts, and the record it leaves
//! (plan `docs/plans/2026-11-30-agent-providers-plan.md`, Task 6).
//!
//! The key crosses here once: `resolve_key` hands it to `Prepared`, `runner::drive`
//! hands it to the provider's request header, and nothing else sees it. It is in
//! no event, no record, no file, no argument and no child's environment, and
//! `Prepared` has no `Debug`. A run's folder holds `record.json` (a hash of the
//! question and a `title`, the question's first 60 characters as one line) and
//! `turn.json` (the question as asked, the tool names, the validated answer, the
//! outcome and how long the run worked: see `thread`); neither holds a key or a header,
//! and neither holds the streamed preview. The question is on disk in
//! both, whole in `turn.json` and its opening in the title. The only provider text
//! besides the validated answer is a failed outcome's `detail` in `turn.json`, which
//! `wire::provider_detail` has already made safe to show. The orchestration takes a sink and no Tauri type,
//! so the commands in `lib.rs` stay thin wrappers around a `Channel`.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;

use super::answer::{validate_in, with_leading_text};
use super::event::{AgentEvent, Outcome};
use super::host_tools::HostTools;
use crate::skill_source::fetch::Fetcher;
use super::key::{key_status, resolve_key, store_key, KeySource};
use super::keystore::{KeyStore, Provider, SecretKey};
use super::mcp_client::McpChild;
use super::models::{choose_provider, resolve_model, PROVIDER_PREF};
use super::runner::{drive_with, from_mcp, system_prompt, Caps, PriorTurn, RunResult};
use super::thread::{self, TurnFile};
use super::wire::wire;
use crate::annotations::asset_annotations_on;
use crate::engine_status::stream::CancelToken;
use crate::engine_status::version::COMMAND_TIMEOUT;
use crate::mcp::registry::host_by_engine_key;
use crate::mcp::switch::ops::context_for;
use crate::mcp_server::agent::{filed_path, scope_path, Agent, Scope};
use crate::mcp_server::places::ServerPlaces;
use crate::mcp_server::strings::{AGENT_SKILL_INSTALL_NOTE, AGENT_SKILL_SEARCH_NOTE};
use crate::mcp_server::tools;
use crate::preferences::PreferencesStore;
use crate::scanner::get_engine_key;
use crate::skill_source::SearchSource;

pub const QUESTION_CAP: usize = 2000;
pub const RUN_TIMEOUT: Duration = Duration::from_secs(600);

/// What a run is about.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Subject {
    Machine,
    Engine { engine_id: String },
    Asset { asset_id: String },
}

/// The one line that tells the model what the run is about, by the names the
/// server's tools use (`public_key`, `public_name`), never a raw home path.
fn subject_line(subject: &Subject) -> String {
    match subject {
        Subject::Machine => "This question is about the whole machine.".into(),
        Subject::Engine { engine_id } => format!("This question is about the engine {}.", tools::public_name(engine_id)),
        Subject::Asset { asset_id } => format!("This question is about {}.", tools::public_key(asset_id)),
    }
}

/// The scope file's content. Its ids are real store keys (an asset's path, a
/// server's `config_path:name`): the server tests membership on those, never
/// on the public ids a model sees. `Err` is a code.
pub fn scope_for(subject: &Subject, p: &ServerPlaces) -> Result<Scope, String> {
    let mut scope = Scope { machine: false, engine_ids: BTreeSet::new(), asset_ids: BTreeSet::new() };
    match subject {
        Subject::Machine => scope.machine = true,
        Subject::Engine { engine_id } => {
            let items = context_for(&p.switch, engine_id, |_| None).items;
            let key = get_engine_key(engine_id);
            if key.is_none() && items.is_empty() {
                return Err("unknown_engine".into());
            }
            scope.engine_ids.insert(engine_id.clone());
            scope.asset_ids.extend(items.into_iter().map(|i| i.key));
            // Annotations key an engine by `get_engine_key`, a different id space from the registry's.
            if let Some(key) = key {
                for a in annotations(p)? {
                    if a.reach.iter().any(|e| e.reached && e.engine_key == key) {
                        scope.asset_ids.insert(a.asset_path);
                    }
                }
            }
        }
        Subject::Asset { asset_id } => {
            // The webview names a row by the raw path the walk found; annotations key it by the stored one.
            let key = {
                let (conn, _) = tools::scanned(p).map_err(|r| r.code().to_string())?;
                crate::preferences::asset_key_for(&conn, asset_id).unwrap_or_else(|| asset_id.clone())
            };
            scope.asset_ids.insert(key.clone());
            let found: Vec<_> = annotations(p)?.into_iter().filter(|a| a.asset_path == key).collect();
            if found.is_empty() {
                return Err("not_found".into());
            }
            for a in found {
                let hosts = a.reach.iter().filter(|e| e.reached).filter_map(|e| host_by_engine_key(&e.engine_key));
                scope.engine_ids.extend(hosts.map(|h| h.id.to_string()));
            }
        }
    }
    Ok(scope)
}

fn annotations(p: &ServerPlaces) -> Result<Vec<crate::annotations::AssetAnnotation>, String> {
    let (conn, _) = tools::scanned(p).map_err(|r| r.code().to_string())?;
    asset_annotations_on(&conn).map_err(|_| "store_unreadable".to_string())
}

/// Where each provider is reached and where the person's keys are kept. A test
/// points the three origins at a loopback mock and the store at a `MemoryStore`.
pub struct Providers {
    anthropic: String,
    openai: String,
    gemini: String,
    pub store: Arc<dyn KeyStore>,
    /// Whether a key from the person's login shell may be used. A mock run turns
    /// it off: its origins are not the providers', and a key from the shell must
    /// never go to one. The shell is still asked whether a key is there (never
    /// for its value), so the status can show all three states.
    pub shell_keys: bool,
}

impl Providers {
    /// Each provider's own origin.
    pub fn new(store: Arc<dyn KeyStore>) -> Self {
        let origin = |p| wire(p).origin().to_string();
        Providers { anthropic: origin(Provider::Anthropic), openai: origin(Provider::OpenAi), gemini: origin(Provider::Gemini), store, shell_keys: true }
    }

    /// All three at one origin, for a mock.
    pub fn all_at(url: &str, store: Arc<dyn KeyStore>) -> Self {
        Providers { anthropic: url.into(), openai: url.into(), gemini: url.into(), store, shell_keys: true }
    }

    /// `key::key_status`: presence only, so a mock run asks the shell too.
    pub async fn key_status(&self, shell: &Path, timeout: Duration) -> Vec<(Provider, KeySource)> {
        key_status(&*self.store, shell, timeout).await
    }

    /// `key::resolve_key`, or the store alone when the shell is off.
    pub async fn key(&self, shell: &Path, provider: Provider, timeout: Duration) -> Option<(SecretKey, KeySource)> {
        if self.shell_keys { resolve_key(&*self.store, shell, provider, timeout).await } else { store_key(&*self.store, provider) }
    }

    pub fn base(&self, provider: Provider) -> &str {
        match provider {
            Provider::Anthropic => &self.anthropic,
            Provider::OpenAi => &self.openai,
            Provider::Gemini => &self.gemini,
        }
    }
}

/// Where a run happens, all of it injectable so tests start no Tauri runtime.
pub struct RunConfig {
    pub places: ServerPlaces,
    /// The binary the agent-mode server is started from.
    pub app_exe: PathBuf,
    /// The login shell a key in the person's environment is asked of.
    pub shell: PathBuf,
    /// The login shell's PATH (`resolve::search_path`).
    pub path_env: String,
    /// The whole run's wall clock.
    pub timeout: Duration,
    pub providers: Providers,
}

/// One run at a time. The slot is held from `prepare` until the run ends or
/// the prepared run is dropped.
#[derive(Clone, Default)]
pub struct Runs(Arc<Mutex<Option<(String, CancelToken)>>>);

fn locked<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    // shortcut: a lock poisoned by a panic keeps working; a panic here is a bug anyway.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

struct Slot(Runs);

impl Drop for Slot {
    fn drop(&mut self) {
        *locked(&(self.0).0) = None;
    }
}

impl Runs {
    fn claim(&self, id: &str, cancel: &CancelToken) -> Option<Slot> {
        let mut live = locked(&self.0);
        if live.is_some() {
            return None;
        }
        *live = Some((id.to_string(), cancel.clone()));
        Some(Slot(self.clone()))
    }

    pub fn is_live(&self) -> bool {
        locked(&self.0).is_some()
    }

    pub fn live_run_id(&self) -> Option<String> {
        locked(&self.0).as_ref().map(|(id, _)| id.clone())
    }

    /// SIGKILL to the live run's process group, for an app exit: tao ends the
    /// process with `std::process::exit`, which runs no destructor, so the
    /// group's own drop never fires. `true` when a signal was sent.
    pub fn kill_live_group(&self) -> bool {
        locked(&self.0).as_ref().is_some_and(|(_, token)| token.kill_group())
    }

    /// Whether `run_id` was the live run. The child's group is interrupted; waiting proposals stay queued (Decision 6).
    pub fn cancel(&self, run_id: &str) -> bool {
        match &*locked(&self.0) {
            Some((id, token)) if id == run_id => {
                token.cancel();
                true
            }
            _ => false,
        }
    }
}

/// What a run leaves behind. No answer, key, helper or config value, and of the
/// question only a hash and its first 60 characters as the `title` (the question
/// and the answer proper are `turn.json`). `engine_id` is the provider's id and
/// `engine_version` the model the run used.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunRecord {
    pub run_id: String,
    pub engine_id: String,
    pub engine_version: Option<String>,
    pub subject: Subject,
    pub question_sha256: String,
    pub started_ms: i64,
    pub ended_ms: Option<i64>,
    pub outcome: Option<Outcome>,
    pub tools_called: Vec<String>,
    pub proposal_ids: Vec<String>,
    pub turns: Option<u32>,
    /// What the provider said the run used; `None` if it never said.
    pub tokens: Option<u64>,
    pub key_source: KeySource,
    /// The thread this run continues or begins; `None` before threads existed.
    #[serde(default)]
    pub thread_id: Option<String>,
    /// The question's first 60 characters on one line, for the history list.
    #[serde(default)]
    pub title: Option<String>,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn unreadable<E>(_: E) -> String {
    "settings_unreadable".to_string()
}

/// A run that has passed every check and holds the slot. No `Debug`: it carries the key.
pub struct Prepared {
    run_id: String,
    dir: PathBuf,
    filed: PathBuf,
    record: RunRecord,
    provider: Provider,
    base_url: String,
    model: String,
    key: SecretKey,
    app_exe: PathBuf,
    path_env: String,
    real_home: PathBuf,
    /// What the first message says: the subject line, then the question.
    question: String,
    /// The question as asked, for `turn.json`.
    asked: String,
    /// The thread's earlier turns, replayed before `question`.
    prior: Vec<PriorTurn>,
    /// The run's own tools, when it was given sources to search. Built from the question as asked and the
    /// earlier turns' questions, never the subject line.
    host: Option<HostTools>,
    places: ServerPlaces,
    cancel: CancelToken,
    timeout: Duration,
    scope: Scope,
    _slot: Slot,
}

impl Prepared {
    pub fn run_id(&self) -> &str {
        &self.run_id
    }

    /// Runs the loop to its end and sends: `Started`, then each tool call and filed proposal as it happens (and,
    /// when the provider streams, its turns, preview text and tool results), then the validated `Answered` when
    /// the run gave one, then one `Finished`. The record is rewritten before `Finished` goes out. The question goes
    /// to the provider and nowhere else; the key goes into one request header. The MCP child is gone when `drive`
    /// returns. A run streams when its provider's `Wire::streams` says so, which is false for every provider today.
    pub async fn run(self, sink: impl FnMut(AgentEvent)) -> RunRecord {
        let stream = wire(self.provider).streams();
        self.run_flushing(sink, stream, TEXT_FLUSH).await
    }
}

/// How often accumulated preview text is sent on.
pub const TEXT_FLUSH: Duration = Duration::from_millis(50);
/// The most one `text_delta` carries, in bytes.
const FRAME_BYTES: usize = 4096;

/// Preview text that has arrived and not yet gone out, so a provider's chunk rate is not the webview's event rate.
/// Text of one turn accumulates; it leaves on the flush tick, before any event of another kind (so order holds),
/// when the next turn's text starts, and in frames of at most `FRAME_BYTES`.
#[derive(Default)]
struct TextBatch {
    turn: u32,
    text: String,
}

impl TextBatch {
    fn add(&mut self, turn: u32, text: String, sink: &mut impl FnMut(AgentEvent)) {
        if turn != self.turn {
            self.flush(sink);
            self.turn = turn;
        }
        self.text.push_str(&text);
    }

    fn flush(&mut self, sink: &mut impl FnMut(AgentEvent)) {
        let mut rest = std::mem::take(&mut self.text);
        while !rest.is_empty() {
            let mut end = rest.len().min(FRAME_BYTES);
            while !rest.is_char_boundary(end) {
                end -= 1;
            }
            let tail = rest.split_off(end);
            sink(AgentEvent::TextDelta { turn: self.turn, text: std::mem::replace(&mut rest, tail) });
        }
    }

    /// The run ended with text still waiting: a stop, a failure or a timeout. The preview is removed on those, so it is not sent.
    fn drop_pending(&mut self) {
        self.text.clear();
    }
}

/// One event from the run's loop on its way to the sink: text waits in `batch`, anything else sends it first.
fn deliver(ev: AgentEvent, batch: &mut TextBatch, record: &mut RunRecord, sink: &mut impl FnMut(AgentEvent), began: Instant, first_text: &mut Option<(u32, u64)>) {
    note_first_text(&ev, began, first_text);
    match ev {
        AgentEvent::TextDelta { turn, text } => batch.add(turn, text, sink),
        other => {
            batch.flush(sink);
            forward(record, sink, other);
        }
    }
}

/// Notes the first text of each turn: `(turn, ms since the run began)`, the latest turn's, for `Finished::ttft_ms`.
fn note_first_text(ev: &AgentEvent, began: Instant, first: &mut Option<(u32, u64)>) {
    if let AgentEvent::TextDelta { turn, .. } = ev {
        if first.is_none_or(|(t, _)| t != *turn) {
            *first = Some((*turn, began.elapsed().as_millis() as u64));
        }
    }
}

fn private_dir(path: &Path) -> std::io::Result<()> {
    fs::DirBuilder::new().recursive(true).mode(0o700).create(path)
}

/// Temp file and rename, 0600 from the first byte.
pub(super) fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = PathBuf::from(format!("{}.tmp", path.display()));
    match fs::remove_file(&tmp) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut file = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
    file.write_all(bytes)?;
    drop(file);
    fs::rename(&tmp, path)
}

fn save_record(dir: &Path, record: &RunRecord) -> std::io::Result<()> {
    write_private(&dir.join("record.json"), &serde_json::to_vec(record)?)
}

/// What `sweep_interrupted` changed at startup, so tests can assert it without logging.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SweptRuns {
    pub marked: usize,
    pub files_removed: usize,
}

/// Best-effort startup sweep of orphaned run folders (T46): removes leftover `scope.json` / legacy
/// `mcp-config.json` and marks any non-live run record with `outcome: None` as `failed:interrupted`.
pub fn sweep_interrupted(runs_dir: &Path, runs: &Runs) -> SweptRuns {
    let mut did = SweptRuns::default();
    let live_id = runs.live_run_id();
    let Ok(entries) = fs::read_dir(runs_dir) else { return did };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
            continue;
        }
        if live_id.as_deref() == dir.file_name().and_then(|n| n.to_str()) {
            continue;
        }
        for name in ["scope.json", "mcp-config.json"] {
            let file = dir.join(name);
            if fs::symlink_metadata(&file).is_ok_and(|m| m.is_file() || m.file_type().is_symlink()) && fs::remove_file(&file).is_ok() {
                did.files_removed += 1;
            }
        }
        let rec_path = dir.join("record.json");
        if !fs::symlink_metadata(&rec_path).is_ok_and(|m| m.is_file()) {
            continue;
        }
        let Ok(bytes) = fs::read(&rec_path) else { continue };
        let Ok(mut record) = serde_json::from_slice::<RunRecord>(&bytes) else { continue };
        if record.outcome.is_none() {
            record.outcome = Some(Outcome::Failed { code: "interrupted".into(), detail: None });
            if save_record(&dir, &record).is_ok() {
                did.marked += 1;
            }
        }
    }
    did
}

/// Every check a start makes, in order, then the run's folder, scope and
/// record. `Err` is a code: `empty_question`, `question_too_long`,
/// `settings_unreadable`, `busy`, a scope code, `no_key`, a model-list code
/// (`authentication_failed`, `rate_limited`, `provider_error`, `unreachable`),
/// `no_model`, `bad_thread` (a `thread_id` that is not a uuid) or `not_saved`. The provider is the stored pick if it has a key,
/// else the first that has one (`models::choose_provider`). Offers no skill search; kept with no production caller on
/// purpose, since the app calls `prepare_with` and the tests that call this need no edit.
pub async fn prepare(cfg: &RunConfig, runs: &Runs, subject: Subject, question: &str, thread_id: Option<&str>) -> Result<Prepared, String> {
    prepare_with(cfg, runs, subject, question, thread_id, Vec::new()).await
}

/// `prepare`, offering `search_skills` over `sources` when there are any. `lib.rs` builds the sources, so this
/// module holds only the trait and never names a vendor CLI.
pub async fn prepare_with(
    cfg: &RunConfig,
    runs: &Runs,
    subject: Subject,
    question: &str,
    thread_id: Option<&str>,
    sources: Vec<Box<dyn SearchSource>>,
) -> Result<Prepared, String> {
    prepare_with_installer(cfg, runs, subject, question, thread_id, sources, None).await
}

/// The fetcher a real run is prepared with: GitHub's. `start_agent_run` asks this and names no fetcher of its own; tests and the
/// dev mock call `prepare_with_installer` with a fetcher on 127.0.0.1. A run with a fetcher is offered `propose_install_skill`,
/// which approval, Undo and the start-up recovery now complete (the `install`, `undo` and `recover` modules of `skill_source`).
pub fn production_fetcher() -> Option<Fetcher> {
    Some(Fetcher::github())
}

/// `prepare_with`, and when `fetcher` is given and there are sources, the run also offers `propose_install_skill`, which
/// reaches GitHub only through that fetcher. The app passes `Fetcher::github()`; a test passes one on 127.0.0.1.
pub async fn prepare_with_installer(
    cfg: &RunConfig,
    runs: &Runs,
    subject: Subject,
    question: &str,
    thread_id: Option<&str>,
    sources: Vec<Box<dyn SearchSource>>,
    fetcher: Option<Fetcher>,
) -> Result<Prepared, String> {
    if question.trim().is_empty() {
        return Err("empty_question".into());
    }
    if question.chars().count() > QUESTION_CAP {
        return Err("question_too_long".into());
    }
    if let Some(id) = thread_id {
        thread::check(id)?;
    }
    let prefs = PreferencesStore::new(&cfg.places.db_path).map_err(unreadable)?;
    let run_id = uuid::Uuid::new_v4().to_string();
    let cancel = CancelToken::new();
    let slot = runs.claim(&run_id, &cancel).ok_or("busy")?;
    // Before the key shell: a subject that cannot run must not start one.
    let scope = scope_for(&subject, &cfg.places)?;
    let line = subject_line(&subject);
    // A uuid with no runs yet is a new thread: nothing to replay.
    let prior = thread_id.map(|id| thread::replay(&cfg.places.agent_runs, id)).unwrap_or_default();
    let status = cfg.providers.key_status(&cfg.shell, COMMAND_TIMEOUT).await;
    let stored = prefs.get_preference(PROVIDER_PREF).map_err(unreadable)?;
    let provider = choose_provider(stored.as_deref(), &status).ok_or("no_key")?;
    let (key, key_source) = cfg.providers.key(&cfg.shell, provider, COMMAND_TIMEOUT).await.ok_or("no_key")?;
    let base_url = cfg.providers.base(provider).to_string();
    let model = resolve_model(&prefs, provider, &base_url, &key).await?;

    let dir = cfg.places.agent_runs.join(&run_id);
    let built = (|| -> std::io::Result<RunRecord> {
        private_dir(&dir)?;
        write_private(&scope_path(&cfg.places.agent_runs, &run_id), &serde_json::to_vec(&scope)?)?;
        let record = RunRecord {
            run_id: run_id.clone(),
            engine_id: provider.id().to_string(),
            engine_version: Some(model.clone()),
            subject,
            question_sha256: hex::encode(Sha256::digest(question.as_bytes())),
            started_ms: now_ms(),
            ended_ms: None,
            outcome: None,
            tools_called: vec![],
            proposal_ids: vec![],
            turns: None,
            tokens: None,
            key_source,
            thread_id: thread_id.map(str::to_string),
            title: Some(thread::title_of(question)),
        };
        save_record(&dir, &record)?;
        Ok(record)
    })();
    let record = built.map_err(|_| {
        let _ = fs::remove_dir_all(&dir);
        "not_saved".to_string()
    })?;
    let host = (!sources.is_empty()).then(|| HostTools::new(sources, question, &prior));
    // The run's own `Agent` opens the scope file written above, the same one the child reads.
    let host = match (host, fetcher) {
        (Some(tools), Some(fetcher)) => {
            let agent = Agent::open(&cfg.places.agent_runs, &run_id).ok_or_else(|| {
                let _ = fs::remove_dir_all(&dir);
                "not_saved".to_string()
            })?;
            Some(tools.with_installer(agent, cfg.places.clone(), fetcher))
        }
        (host, _) => host,
    };
    Ok(Prepared {
        filed: filed_path(&cfg.places.agent_runs, &run_id),
        run_id,
        dir,
        record,
        provider,
        base_url,
        model,
        key,
        app_exe: cfg.app_exe.clone(),
        path_env: cfg.path_env.clone(),
        real_home: cfg.places.home.clone(),
        question: format!("{line}\n\n{question}"),
        asked: question.to_string(),
        prior,
        host,
        places: cfg.places.clone(),
        cancel,
        timeout: cfg.timeout,
        scope,
        _slot: slot,
    })
}

fn forward(record: &mut RunRecord, sink: &mut impl FnMut(AgentEvent), ev: AgentEvent) {
    if let AgentEvent::ToolCalled { tool, .. } = &ev {
        record.tools_called.push(tool.clone());
    }
    sink(ev);
}

/// Ids the agent-mode server appended since last read, each sent once.
fn emit_filed(filed: &Path, sent: &mut Vec<String>, record: &mut RunRecord, sink: &mut impl FnMut(AgentEvent)) {
    let text = fs::read_to_string(filed).unwrap_or_default();
    // A last line with no newline may be half written; only finished lines count.
    let whole = text.rsplit_once('\n').map_or("", |(done, _)| done);
    for id in whole.lines().map(str::trim) {
        // The ids go to the webview and the record, so only a proposal id's shape passes.
        if uuid::Uuid::parse_str(id).is_ok() && !sent.iter().any(|s| s == id) {
            sent.push(id.to_string());
            record.proposal_ids.push(id.to_string());
            sink(AgentEvent::ProposalFiled { proposal_id: id.to_string() });
        }
    }
}

impl Prepared {
    /// `run` with the two things a test must set: whether the run streams, and how often accumulated preview
    /// text is flushed (`TEXT_FLUSH` in production).
    pub async fn run_flushing(self, mut sink: impl FnMut(AgentEvent), stream: bool, flush: Duration) -> RunRecord {
        let began = Instant::now();
        let mut first_text: Option<(u32, u64)> = None;
        let mut batch = TextBatch::default();
        let Prepared { run_id, dir, filed, mut record, provider, base_url, model, key, app_exe, path_env, real_home, question, asked, prior, mut host, places, cancel, timeout, scope, _slot } =
            self;
        sink(AgentEvent::Started { run_id: run_id.clone() });
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut sent = Vec::new();
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        // A zero period would panic; a test that wants "never" passes a long one.
        let mut text_tick = tokio::time::interval(flush.max(Duration::from_millis(1)));
        let caps = Caps { wall: timeout, stream, ..Caps::default() };
        // A child that would not start ends the run with its own code (`mcp_start`, `mcp_timeout`, ...).
        let result = match McpChild::start(&app_exe, &run_id, &real_home, &path_env, &cancel).await {
            Err(code) => RunResult { outcome: from_mcp(code), turns: 0, tokens: None, answer_raw: None, answer_text: None, ended: None },
            Ok(mut child) => {
                let base = system_prompt(caps.stream);
                let system = match &host {
                    Some(h) if h.can_install() => format!("{base}\n{AGENT_SKILL_SEARCH_NOTE} {AGENT_SKILL_INSTALL_NOTE}"),
                    Some(_) => format!("{base}\n{AGENT_SKILL_SEARCH_NOTE}"),
                    None => base,
                };
                let mut to_loop = |ev| drop(tx.send(ev));
                let mut working = pin!(drive_with(wire(provider), &base_url, &model, &key, &mut child, host.as_mut(), &system, &question, &prior, &caps, &cancel, &mut to_loop));
                loop {
                    tokio::select! {
                        r = &mut working => break r,
                        Some(ev) = rx.recv() => deliver(ev, &mut batch, &mut record, &mut sink, began, &mut first_text),
                        _ = text_tick.tick() => batch.flush(&mut sink),
                        _ = tick.tick() => {
                            batch.flush(&mut sink);
                            emit_filed(&filed, &mut sent, &mut record, &mut sink)
                        }
                    }
                }
            }
        };
        while let Ok(ev) = rx.try_recv() {
            deliver(ev, &mut batch, &mut record, &mut sink, began, &mut first_text);
        }
        // A reply that ended sent its text at its own `turn_ended`; what is left belongs to a reply that did not.
        batch.drop_pending();
        emit_filed(&filed, &mut sent, &mut record, &mut sink);

        let mut outcome = result.outcome;
        // An answer that fails the schema is not shown; the run has failed.
        let mut answer = None;
        if outcome == Outcome::Answered {
            // A machine run resolves the model's public ids against the store's keys; a scoped one against its own.
            let keys: Vec<String> = if scope.machine {
                annotations(&places).map(|a| a.into_iter().map(|a| a.asset_path).collect()).unwrap_or_default()
            } else {
                vec![]
            };
            answer = result.answer_raw.and_then(|r| validate_in(&with_leading_text(&r, result.answer_text.as_deref()), &scope, &sent, &keys));
            if answer.is_none() {
                outcome = Outcome::Failed { code: "unreadable_answer".into(), detail: None };
            }
        }
        // One figure for `turn.json` and for `finished`, so a reopened turn reads what the live one said.
        let worked_ms = began.elapsed().as_millis() as u64;
        record.ended_ms = Some(now_ms());
        record.outcome = Some(outcome.clone());
        record.turns = Some(result.turns);
        record.tokens = result.tokens;
        // The audit copy is best effort once the run is over: the answer has been given.
        let _ = save_record(&dir, &record);
        let _ = thread::write_turn(&dir, &TurnFile { question: asked, tool_calls: record.tools_called.clone(), answer: answer.clone(), outcome: outcome.clone(), worked_ms: Some(worked_ms) });
        // The child and its group are gone (`drive` returned and dropped it), so nothing reads the scope now.
        // A failure changes nothing; the record stays.
        let _ = fs::remove_file(dir.join("scope.json"));
        // The slot goes first, so a client that starts the next run on `Finished` is never `busy`.
        drop(_slot);
        if let Some(answer) = answer {
            sink(AgentEvent::Answered { answer });
        }
        let ttft_ms = first_text.filter(|(turn, _)| *turn == result.turns).map(|(_, ms)| ms);
        sink(AgentEvent::Finished { outcome, turns: Some(result.turns), tokens: result.tokens, ttft_ms, worked_ms });
        record
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deltas(batch: &mut TextBatch, adds: &[(u32, &str)], flush: bool) -> Vec<(u32, String)> {
        let mut out = Vec::new();
        let mut sink = |e: AgentEvent| {
            if let AgentEvent::TextDelta { turn, text } = e {
                out.push((turn, text));
            }
        };
        for (turn, text) in adds {
            batch.add(*turn, text.to_string(), &mut sink);
        }
        if flush {
            batch.flush(&mut sink);
        }
        out
    }

    #[test]
    fn deltas_that_arrive_between_flushes_leave_as_one_event_with_the_same_text() {
        let adds: Vec<(u32, &str)> = (0..200).map(|_| (1, "x")).collect();
        assert_eq!(deltas(&mut TextBatch::default(), &adds, true), [(1, "x".repeat(200))]);
        assert_eq!(deltas(&mut TextBatch::default(), &[], true), [], "nothing pending sends nothing");
    }

    #[test]
    fn a_frame_is_at_most_4_kib_and_never_splits_a_character() {
        let text = "é世🙂".repeat(2_000); // 18,000 bytes of two-, three- and four-byte characters
        let got = deltas(&mut TextBatch::default(), &[(1, &text)], true);
        assert!(got.len() >= 5 && got.iter().all(|(_, t)| t.len() <= FRAME_BYTES && !t.is_empty()), "{:?}", got.iter().map(|(_, t)| t.len()).collect::<Vec<_>>());
        assert_eq!(got.iter().map(|(_, t)| t.as_str()).collect::<String>(), text);
    }

    #[test]
    fn a_new_turns_text_sends_the_old_turns_first_and_never_joins_it() {
        let mut batch = TextBatch::default();
        assert_eq!(deltas(&mut batch, &[(1, "one "), (1, "more"), (2, "two")], false), [(1, "one more".to_string())]);
        assert_eq!(deltas(&mut batch, &[], true), [(2, "two".to_string())]);
    }

    #[test]
    fn dropped_text_is_never_sent() {
        let mut batch = TextBatch::default();
        assert_eq!(deltas(&mut batch, &[(1, "draft")], false), []);
        batch.drop_pending();
        assert_eq!(deltas(&mut batch, &[], true), []);
    }
}
