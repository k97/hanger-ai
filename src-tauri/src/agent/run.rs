//! One agent run: the folder it gets, the scope it is asked about, the single
//! `claude` child it starts, and the record it leaves (plan
//! `docs/plans/2026-11-28-phaseB-agent-plan.md`, Decisions 1, 3, 4, 5, 6, 9).
//!
//! The key crosses here once: `spawn_auth` hands it over, `child_env` puts it
//! in the child's environment, and nothing else sees it. It is in no event, no
//! record, no file and no argument, and `Prepared` has no `Debug`. The
//! orchestration takes a sink and no Tauri type, so the commands in `lib.rs`
//! stay thin wrappers around a `Channel`.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;

use super::answer::validate_in;
use super::claude::{claude_argv, parse_line, write_mcp_config, AgentEvent, Outcome, ParseState};
use super::key::{key_source_in_shell, spawn_auth, KeySource, SpawnAuth};
use crate::annotations::asset_annotations_on;
use crate::engine_status::auth::{auth_text, parse_auth, AuthState};
use crate::engine_status::clis::cli_for;
use crate::engine_status::resolve::resolve_in;
use crate::engine_status::run::{run_capture, run_capture_both};
use crate::engine_status::stream::{run_streaming, CancelToken, Ended};
use crate::engine_status::version::{is_newer, parse_version, COMMAND_TIMEOUT};
use crate::mcp::registry::host_by_engine_key;
use crate::mcp::switch::ops::context_for;
use crate::mcp_server::agent::{filed_path, scope_path, Scope};
use crate::mcp_server::places::ServerPlaces;
use crate::mcp_server::tools;
use crate::preferences::PreferencesStore;
use crate::scanner::get_engine_key;

/// The engines Hanger can run. The person picks one; there is no default.
pub const AGENT_ENGINES: &[&str] = &["claude-code"];
/// The preference holding that pick, unset until the person sets it.
pub const AGENT_ENGINE_PREF: &str = "agent_engine";
/// The oldest Claude Code the spike proved (`docs/plans/research/2026-11-28-phaseB-spike-results.md`).
pub const MIN_CLAUDE: &str = "2.1.332";
pub const QUESTION_CAP: usize = 2000;
pub const RUN_TIMEOUT: Duration = Duration::from_secs(600);

/// Claude refuses some commands inside what it thinks is its own session.
const NOT_A_SESSION: (&str, &str) = ("CLAUDE_CODE_CHILD_SESSION", "");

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

/// Where a run happens, all of it injectable so tests start no Tauri runtime.
pub struct RunConfig {
    pub places: ServerPlaces,
    /// The binary the agent-mode server is started from.
    pub app_exe: PathBuf,
    /// The login shell the key is asked of.
    pub shell: PathBuf,
    /// The login shell's PATH (`resolve::search_path`).
    pub path_env: String,
    pub timeout: Duration,
}

/// What asking the engine for its version came to. `Unknown` is any answer
/// Hanger cannot read a version from (timed out, would not start, printed
/// nothing parseable): it is not "too old".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum VersionCheck {
    Known { version: String, ok: bool },
    Unknown,
}

/// Whether the engine is signed in with a subscription. `Unknown` is a status
/// command that gave no result in time: it is not "no key".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Subscription {
    Yes,
    No,
    Unknown,
}

/// `version` and `subscription` are `None` until an installed engine was asked.
#[derive(Debug, Clone, Serialize)]
pub struct AgentReadiness {
    pub engine_id: Option<String>,
    pub installed: bool,
    pub version: Option<VersionCheck>,
    pub key: KeySource,
    pub subscription: Option<Subscription>,
    pub busy: bool,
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

/// What a run leaves behind. No question, answer, key, helper or config value:
/// the question is kept as a hash.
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
    pub cost_usd_estimate: Option<f64>,
    pub key_source: KeySource,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// The picked engine, `Ok(None)` when none is picked, and `settings_unreadable`
/// when the store that holds the pick cannot be read: that is not "no engine".
fn chosen_engine(p: &ServerPlaces) -> Result<Option<String>, String> {
    fn unreadable<E>(_: E) -> String {
        "settings_unreadable".to_string()
    }
    let store = PreferencesStore::new(&p.db_path).map_err(unreadable)?;
    let pick = store.get_preference(AGENT_ENGINE_PREF).map_err(unreadable)?;
    Ok(pick.filter(|e| AGENT_ENGINES.contains(&e.as_str())))
}

async fn version_of(bin: &Path, path_env: &str) -> VersionCheck {
    let out = run_capture(bin, &["--version"], None, &[("PATH", path_env), NOT_A_SESSION], COMMAND_TIMEOUT).await;
    match out.filter(|o| o.ok).and_then(|o| parse_version(&o.stdout)) {
        Some(version) => VersionCheck::Known { ok: meets_minimum(&version), version },
        None => VersionCheck::Unknown,
    }
}

/// Which `authMethod` means a subscription is unmeasured (`engine_status::auth`), so
/// this says only what is known: signed in by a method that is not an API key or the Console.
async fn subscription_of(engine: &str, bin: &Path, path_env: &str) -> Subscription {
    let Some((argv, probe)) = cli_for(engine).and_then(|c| c.auth) else { return Subscription::No };
    let Some(out) = run_capture_both(bin, argv, None, &[("PATH", path_env), NOT_A_SESSION], COMMAND_TIMEOUT).await else {
        return Subscription::Unknown;
    };
    let state = parse_auth(probe, Some(auth_text(&out.stdout, &out.stderr)));
    if matches!(state, AuthState::SignedIn { method: Some(m) } if !m.contains("api") && m != "console") {
        Subscription::Yes
    } else {
        Subscription::No
    }
}

fn meets_minimum(version: &str) -> bool {
    is_newer(MIN_CLAUDE, version) == Some(false)
}

/// `Err` is `settings_unreadable`: the store holding the engine pick would not open.
pub async fn readiness(cfg: &RunConfig, runs: &Runs) -> Result<AgentReadiness, String> {
    let mut out = AgentReadiness {
        engine_id: None,
        installed: false,
        version: None,
        key: KeySource::None,
        subscription: None,
        busy: runs.is_live(),
    };
    let Some(engine) = chosen_engine(&cfg.places)? else { return Ok(out) };
    out.engine_id = Some(engine.clone());
    let Some(bin) = cli_for(&engine).and_then(|c| resolve_in(c.bin, &cfg.path_env)) else { return Ok(out) };
    out.installed = true;
    // Presence only: a readiness check holds no key, so a poll leaves none in memory.
    let (version, subscription, key) = tokio::join!(
        version_of(&bin, &cfg.path_env),
        subscription_of(&engine, &bin, &cfg.path_env),
        key_source_in_shell(&cfg.shell, COMMAND_TIMEOUT)
    );
    out.version = Some(version);
    out.subscription = Some(subscription);
    out.key = key;
    Ok(out)
}

/// The child's whole environment (Decision 9): the login shell's PATH, the run
/// folder as HOME, and the key when there is one. `run_streaming` clears the
/// rest, so a stale key in Hanger's own environment never reaches the child.
pub fn child_env(path_env: &str, run_dir: &Path, auth: Option<&SpawnAuth>) -> Vec<(String, String)> {
    let mut envs = vec![("PATH".to_string(), path_env.to_string()), ("HOME".to_string(), run_dir.to_string_lossy().into_owned())];
    if let Some((name, value)) = auth.map(SpawnAuth::env) {
        envs.push((name.to_string(), value.to_string()));
    }
    envs
}

/// A run that has passed every check and holds the slot. No `Debug`: it carries the key.
pub struct Prepared {
    run_id: String,
    dir: PathBuf,
    filed: PathBuf,
    record: RunRecord,
    program: PathBuf,
    argv: Vec<String>,
    envs: Vec<(String, String)>,
    /// What goes on stdin: the subject line, then the question.
    question: String,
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
}

fn private_dir(path: &Path) -> std::io::Result<()> {
    fs::DirBuilder::new().recursive(true).mode(0o700).create(path)
}

/// Temp file and rename, 0600 from the first byte.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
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

/// Every check a start makes, in order, then the run's folder, scope and
/// record. `Err` is a code: `empty_question`, `question_too_long`,
/// `settings_unreadable`, `no_engine`, `not_installed`, `version_unknown`,
/// `needs_update`, `busy`, `no_key`, or a scope code.
pub async fn prepare(cfg: &RunConfig, runs: &Runs, subject: Subject, question: &str) -> Result<Prepared, String> {
    if question.trim().is_empty() {
        return Err("empty_question".into());
    }
    if question.chars().count() > QUESTION_CAP {
        return Err("question_too_long".into());
    }
    let engine_id = chosen_engine(&cfg.places)?.ok_or("no_engine")?;
    let program = cli_for(&engine_id).and_then(|c| resolve_in(c.bin, &cfg.path_env)).ok_or("not_installed")?;
    let version = match version_of(&program, &cfg.path_env).await {
        VersionCheck::Known { version, ok: true } => version,
        VersionCheck::Known { .. } => return Err("needs_update".into()),
        VersionCheck::Unknown => return Err("version_unknown".into()),
    };
    let run_id = uuid::Uuid::new_v4().to_string();
    let cancel = CancelToken::new();
    let slot = runs.claim(&run_id, &cancel).ok_or("busy")?;
    // Before the key shell: a subject that cannot run must not start one.
    let scope = scope_for(&subject, &cfg.places)?;
    let line = subject_line(&subject);
    let (key_source, auth) = spawn_auth(&cfg.shell, COMMAND_TIMEOUT).await;
    let auth = auth.ok_or("no_key")?;

    let dir = cfg.places.agent_runs.join(&run_id);
    let built = (|| -> std::io::Result<(Vec<String>, Vec<(String, String)>, RunRecord)> {
        private_dir(&dir.join("cwd"))?;
        write_private(&scope_path(&cfg.places.agent_runs, &run_id), &serde_json::to_vec(&scope)?)?;
        let record = RunRecord {
            run_id: run_id.clone(),
            engine_id,
            engine_version: Some(version),
            subject,
            question_sha256: hex::encode(Sha256::digest(question.as_bytes())),
            started_ms: now_ms(),
            ended_ms: None,
            outcome: None,
            tools_called: vec![],
            proposal_ids: vec![],
            turns: None,
            cost_usd_estimate: None,
            key_source,
        };
        save_record(&dir, &record)?;
        let config = write_mcp_config(&dir, &cfg.app_exe, &run_id, &cfg.places.home)?;
        Ok((claude_argv(&config, &auth), child_env(&cfg.path_env, &dir, Some(&auth)), record))
    })();
    let (argv, envs, record) = built.map_err(|_| {
        let _ = fs::remove_dir_all(&dir);
        "not_saved".to_string()
    })?;
    Ok(Prepared {
        filed: filed_path(&cfg.places.agent_runs, &run_id),
        run_id,
        dir,
        record,
        program,
        argv,
        envs,
        question: format!("{line}\n\n{question}"),
        places: cfg.places.clone(),
        cancel,
        timeout: cfg.timeout,
        scope,
        _slot: slot,
    })
}

fn forward(record: &mut RunRecord, sink: &mut impl FnMut(AgentEvent), ev: AgentEvent) {
    if let AgentEvent::ToolCalled { tool } = &ev {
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

/// The parser's own result when it reached one; otherwise how the child ended.
fn settle(parsed: bool, ended: Ended, state: ParseState) -> (Outcome, Option<u32>, Option<f64>) {
    let failed = |code: &str| (Outcome::Failed { code: code.into() }, None, None);
    if !parsed {
        match ended {
            Ended::Cancelled => return (Outcome::Cancelled, None, None),
            Ended::TimedOut => return (Outcome::TimedOut, None, None),
            Ended::NotStarted => return failed("not_started"),
            Ended::Exited { .. } => {}
        }
    }
    match state.finish() {
        AgentEvent::Finished { outcome, turns, cost_usd_estimate } => (outcome, turns, cost_usd_estimate),
        _ => failed("unreadable_stream"),
    }
}

impl Prepared {
    /// Runs the child to its end and sends: `Started`, then each tool call and
    /// filed proposal as it happens, then the validated `Answered` when the run
    /// gave one, then one `Finished`. The record is
    /// rewritten before `Finished` goes out. The question is on the child's
    /// stdin and nowhere else; the child is stopped when its result arrives or
    /// when it calls a tool Hanger did not offer.
    pub async fn run(self, mut sink: impl FnMut(AgentEvent)) -> RunRecord {
        let Prepared { run_id, dir, filed, mut record, program, argv, envs, question, places, cancel, timeout, scope, _slot } = self;
        sink(AgentEvent::Started { run_id });
        let (tx, mut rx) = mpsc::unbounded_channel();
        let (mut state, mut parsed, mut sent) = (ParseState::default(), false, Vec::new());
        let (stop, cwd) = (cancel.clone(), dir.join("cwd"));
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        let ended = {
            let mut stream = pin!(run_streaming(
                &program,
                &argv,
                Some(question.as_bytes()),
                &envs,
                &cwd,
                timeout,
                cancel,
                |line| {
                    for ev in parse_line(line, &mut state) {
                        if matches!(ev, AgentEvent::Finished { .. }) {
                            // Held back so `Finished` is last; the result ends the child, so stop it.
                            parsed = true;
                            stop.cancel();
                        } else {
                            let _ = tx.send(ev);
                        }
                    }
                },
            ));
            loop {
                tokio::select! {
                    ended = &mut stream => break ended,
                    Some(ev) = rx.recv() => forward(&mut record, &mut sink, ev),
                    _ = tick.tick() => emit_filed(&filed, &mut sent, &mut record, &mut sink),
                }
            }
        };
        while let Ok(ev) = rx.try_recv() {
            forward(&mut record, &mut sink, ev);
        }
        emit_filed(&filed, &mut sent, &mut record, &mut sink);

        let raw = state.take_structured();
        let (mut outcome, turns, cost) = settle(parsed, ended, state);
        // An answer that fails the schema is not shown; the run has failed.
        let mut answer = None;
        if outcome == Outcome::Answered {
            // A machine run resolves the model's public ids against the store's keys; a scoped one against its own.
            let keys: Vec<String> = if scope.machine {
                annotations(&places).map(|a| a.into_iter().map(|a| a.asset_path).collect()).unwrap_or_default()
            } else {
                vec![]
            };
            answer = raw.and_then(|r| validate_in(&r, &scope, &sent, &keys));
            if answer.is_none() {
                outcome = Outcome::Failed { code: "unreadable_answer".into() };
            }
        }
        record.ended_ms = Some(now_ms());
        record.outcome = Some(outcome.clone());
        record.turns = turns;
        record.cost_usd_estimate = cost;
        // The audit copy is best effort once the run is over: the answer has been given.
        let _ = save_record(&dir, &record);
        // The child and its group are gone (`run_streaming` returned), so nothing reads these now. The
        // config holds the real home path and neither holds a key; the record stays. A failure changes nothing.
        for name in ["mcp-config.json", "scope.json"] {
            let _ = fs::remove_file(dir.join(name));
        }
        // The slot goes first, so a client that starts the next run on `Finished` is never `busy`.
        drop(_slot);
        if let Some(answer) = answer {
            sink(AgentEvent::Answered { answer });
        }
        sink(AgentEvent::Finished { outcome, turns, cost_usd_estimate: cost });
        record
    }
}
