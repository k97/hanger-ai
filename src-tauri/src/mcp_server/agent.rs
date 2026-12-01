//! Agent mode, `<binary> mcp --agent <run-id>`: the server Hanger's own agent
//! runs through (plan `docs/plans/2026-11-28-phaseB-agent-plan.md`, Decisions
//! 1 to 3 and 8). Hanger launches it, never the user; the run's scope is a
//! file the app wrote before the run started.
//!
//! In-scope reads answer from the same sanitised tools as the user-facing
//! server. Everything else is a proposal in P1's queue: a read outside the
//! scope waits for the person (up to `AGENT_WAIT`), a write returns at once.
//! The run folder gets one append-only file, `filed`, and nothing else.

use std::collections::{BTreeSet, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rmcp::model::JsonObject;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::places::ServerPlaces;
use super::proposals::{self, Ask, ReadTool, Status};
use super::tools::{self, public_key, Refusal};
use super::{now_ms, strings, text_arg, to_value, MAX_LIMIT, TOOLS};

pub use super::proposals::MAX_WAITING_PER_RUN;

/// How long a read waits for the person before it answers `waiting`.
pub const AGENT_WAIT: Duration = Duration::from_secs(120);

/// What a run was asked about. `asset_ids` are real store keys (an asset's
/// path, or a server's `config_path:name`), never the public ids a model
/// sees: two assets can share a public id, and membership is tested on the
/// one real key it resolves to.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scope {
    pub machine: bool,
    pub engine_ids: BTreeSet<String>,
    pub asset_ids: BTreeSet<String>,
}

pub fn scope_path(runs: &Path, run_id: &str) -> PathBuf {
    runs.join(run_id).join("scope.json")
}

/// One proposal id per line, the run's own count of what it has filed.
pub fn filed_path(runs: &Path, run_id: &str) -> PathBuf {
    runs.join(run_id).join("filed")
}

/// Lowercase hex and `-`, 1 to 64 characters: nothing that can leave the runs folder.
pub fn valid_run_id(s: &str) -> bool {
    (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b) || b == b'-')
}

/// Each tool agent mode offers and the `Ask` verbs it may file: the one table
/// the dispatch and the Q10 test both walk. Q10, amended 2026-12-01 by round 61
/// answer 5: on and off, undo, add and remove (by Registry id or an existing
/// entry), loading a profile, and the install of one skill as a proposal; no
/// restore, no skill update, no plugin install or update. The install tool is
/// not in this table: it runs in the app's process, beside the child
/// (`agent::host_tools::HOST_TOOLS`, the second walk of the same test), and
/// reaches this module only through `Agent::file_pinned`.
pub const AGENT_TOOLS: &[(&str, &[&str])] = &[
    ("list_engines", &[]),
    ("engine_context", &["read"]),
    ("find_assets", &[]),
    ("reach", &["read"]),
    ("findings", &[]),
    ("get_proposal", &[]),
    ("propose_server_switch", &["server"]),
    ("propose_skill_switch", &["skill"]),
    ("propose_undo", &["undo"]),
    ("propose_server_add", &["add"]),
    ("propose_server_remove", &["remove"]),
    ("propose_registry_add", &["add_from_registry"]),
    ("propose_preset_load", &["apply_profile"]),
];

type Run = fn(&Agent, &ServerPlaces, &JsonObject, Option<&'static str>) -> Result<Value, Refusal>;

pub struct AgentSpec {
    pub name: &'static str,
    run: Run,
}

/// The user-facing tool of this name, run as P1 wrote it.
fn plain(name: &str, p: &ServerPlaces, a: &JsonObject, by: Option<&'static str>) -> Result<Value, Refusal> {
    TOOLS.iter().find(|t| t.text.0 == name).map_or(Err(Refusal::NotFound), |t| (t.run)(p, a, by))
}

/// Agent mode's dispatch, one entry per `AGENT_TOOLS` row in the same order.
pub const AGENT_SPECS: [AgentSpec; 13] = [
    AgentSpec { name: "list_engines", run: |_, p, a, by| plain("list_engines", p, a, by) },
    AgentSpec { name: "engine_context", run: |ag, p, a, by| ag.read(p, ReadTool::EngineContext, &text_arg(a, "engine_id"), by) },
    AgentSpec {
        name: "find_assets",
        run: |ag, p, a, _| {
            let limit = a.get("limit").and_then(Value::as_u64).unwrap_or(MAX_LIMIT) as usize;
            to_value(tools::find_assets_in(p, &text_arg(a, "query"), limit, &|id| ag.owns(id)))
        },
    },
    AgentSpec { name: "reach", run: |ag, p, a, by| ag.read(p, ReadTool::Reach, &text_arg(a, "asset_id"), by) },
    AgentSpec { name: "findings", run: |ag, p, _, _| to_value(tools::findings_in(p, &|path| ag.owns(path))) },
    AgentSpec { name: "get_proposal", run: |_, p, a, by| plain("get_proposal", p, a, by) },
    AgentSpec { name: "propose_server_switch", run: |ag, p, a, by| ag.write(p, || plain("propose_server_switch", p, a, by)) },
    AgentSpec { name: "propose_skill_switch", run: |ag, p, a, by| ag.write(p, || plain("propose_skill_switch", p, a, by)) },
    AgentSpec { name: "propose_undo", run: |ag, p, a, by| ag.write(p, || plain("propose_undo", p, a, by)) },
    AgentSpec { name: "propose_server_add", run: |ag, p, a, by| ag.write(p, || plain("propose_server_add", p, a, by)) },
    AgentSpec { name: "propose_server_remove", run: |ag, p, a, by| ag.write(p, || plain("propose_server_remove", p, a, by)) },
    AgentSpec { name: "propose_registry_add", run: |ag, p, a, by| ag.write(p, || plain("propose_registry_add", p, a, by)) },
    AgentSpec { name: "propose_preset_load", run: |ag, p, a, by| ag.write(p, || plain("propose_preset_load", p, a, by)) },
];

/// Whether agent mode offers the tool called `name`.
pub fn offers(name: &str) -> bool {
    AGENT_TOOLS.iter().any(|(n, _)| *n == name)
}

/// The output schema `find_assets` and `findings` carry in agent mode: the one field that differs.
pub fn outside_scope_schema() -> JsonObject {
    let schema = json!({
        "type": "object",
        "properties": { "result": { "type": "object", "properties": {
            "outside_scope_count": { "type": "integer", "description": strings::AGENT_OUTSIDE_SCOPE_COUNT }
        } } }
    });
    schema.as_object().cloned().unwrap_or_default()
}

/// One run: its scope, where it records what it filed, and the reads the person has allowed.
pub struct Agent {
    scope: Scope,
    filed: PathBuf,
    /// Reads the person approved, by tool and Hanger's spelling of the id. Memory only: a new run asks again.
    granted: Mutex<HashSet<(ReadTool, String)>>,
    /// Held from the per-run count to the append, so two calls cannot both pass a cap of two.
    filing: Mutex<()>,
}

fn locked<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    // shortcut: a lock poisoned by a panic keeps working; a panic here is a bug anyway.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Agent {
    /// `None` for an invalid run id, or a scope file that is missing or unreadable.
    pub fn open(runs: &Path, run_id: &str) -> Option<Agent> {
        if !valid_run_id(run_id) {
            return None;
        }
        let scope = serde_json::from_slice(&fs::read(scope_path(runs, run_id)).ok()?).ok()?;
        Some(Agent { scope, filed: filed_path(runs, run_id), granted: Mutex::default(), filing: Mutex::default() })
    }

    pub fn run(&self, name: &str, p: &ServerPlaces, args: &JsonObject, by: Option<&'static str>) -> Result<Value, Refusal> {
        AGENT_SPECS.iter().find(|s| s.name == name).map_or(Err(Refusal::NotFound), |s| (s.run)(self, p, args, by))
    }

    /// Whether the run was asked about the asset whose real key is `key`.
    fn owns(&self, key: &str) -> bool {
        self.scope.machine || self.scope.asset_ids.contains(key)
    }

    fn filed_ids(&self) -> Vec<String> {
        fs::read_to_string(&self.filed).unwrap_or_default().lines().map(str::to_string).collect()
    }

    /// The count against `MAX_WAITING_PER_RUN`: this run's ids the queue still lists as waiting.
    fn waiting_here(&self, p: &ServerPlaces) -> usize {
        let mine = self.filed_ids();
        proposals::waiting(&p.proposals, now_ms()).iter().filter(|w| mine.contains(&w.id)).count()
    }

    /// Runs `file` (one of P1's filing functions) unless this run already has
    /// two proposals waiting, and records the id it filed.
    fn file(&self, p: &ServerPlaces, file: impl FnOnce() -> Result<Value, Refusal>) -> Result<(Value, String), Refusal> {
        let guard = locked(&self.filing);
        self.file_held(&guard, p, file)
    }

    /// `file` for a caller that already holds the filing guard.
    fn file_held(&self, _held: &std::sync::MutexGuard<'_, ()>, p: &ServerPlaces, file: impl FnOnce() -> Result<Value, Refusal>) -> Result<(Value, String), Refusal> {
        if self.waiting_here(p) >= MAX_WAITING_PER_RUN {
            return Err(Refusal::WaitingFull);
        }
        let value = file()?;
        let id = value["result"]["id"].as_str().ok_or(Refusal::Unreadable)?.to_string();
        let recorded = OpenOptions::new()
            .append(true)
            .create(true)
            .mode(0o600)
            .open(&self.filed)
            .and_then(|mut f| f.write_all(format!("{id}\n").as_bytes()));
        if recorded.is_err() {
            // An id the cap cannot see is a proposal the person could still approve, so it goes.
            let _ = fs::remove_file(p.proposals.join(format!("{id}.json")));
            return Err(Refusal::NotSaved);
        }
        Ok((value, id))
    }

    /// Whether this run may file another proposal: its own cap, then the queue's. A caller about to spend network calls
    /// on a pin asks first, so a refusal costs none; `file_pinned` asks again under the lock.
    pub fn has_room(&self, p: &ServerPlaces) -> Result<(), Refusal> {
        if self.waiting_here(p) >= MAX_WAITING_PER_RUN {
            return Err(Refusal::WaitingFull);
        }
        if proposals::waiting(&p.proposals, now_ms()).len() >= proposals::MAX_WAITING {
            return Err(Refusal::QueueFull);
        }
        Ok(())
    }

    /// Files an install the Agent's host tool pinned and staged, through the same cap, queue and `filed` list as the
    /// child's own propose tools. The ask holds only what Hanger resolved; this does no network.
    pub fn file_pinned(&self, p: &ServerPlaces, ask: Ask) -> Result<Value, Refusal> {
        self.write(p, || to_value(proposals::propose_install(p, ask, Some(proposals::AGENT_ASKER), now_ms())))
    }

    /// A propose tool: filed at once, with the note for a run.
    fn write(&self, p: &ServerPlaces, file: impl FnOnce() -> Result<Value, Refusal>) -> Result<Value, Refusal> {
        let (mut value, _) = self.file(p, file)?;
        value["result"]["note"] = json!(strings::AGENT_PROPOSAL_FILED);
        Ok(value)
    }

    /// `engine_context` and `reach`: answered inside the scope or once allowed, otherwise a read proposal.
    fn read(&self, p: &ServerPlaces, tool: ReadTool, id: &str, by: Option<&'static str>) -> Result<Value, Refusal> {
        let answer = || match tool {
            ReadTool::EngineContext => to_value(tools::engine_context(p, id)),
            ReadTool::Reach => to_value(tools::reach(p, id)),
        };
        let (spelling, inside) = match tool {
            ReadTool::EngineContext => (id.to_string(), self.scope.machine || self.scope.engine_ids.contains(id)),
            ReadTool::Reach => {
                // The id is resolved against the live data, whatever the scope: exactly one asset may carry it, and its real key is what the scope holds.
                let mut real = tools::reach_targets(p, id)?;
                match real.len() {
                    0 => return Err(Refusal::NotFound),
                    1 => (public_key(&real[0]), self.owns(&real.remove(0))),
                    _ => return Err(Refusal::Ambiguous),
                }
            }
        };
        let key = (tool, spelling.clone());
        if inside || locked(&self.granted).contains(&key) {
            return answer();
        }
        // An earlier ask of this run, so a repeat call joins it and an approval after the wait is honoured.
        // Looked up under the filing guard, so two identical calls cannot both file.
        let ask = Ask::Read { tool, id: spelling };
        let now = now_ms();
        let held = locked(&self.filing);
        let prior = self
            .filed_ids()
            .iter()
            .filter_map(|i| proposals::load(&p.proposals, i, now))
            .find(|pr| pr.ask == ask && matches!(pr.status, Status::Waiting | Status::Applied { .. } | Status::Declined));
        let proposal_id = match prior {
            Some(pr) if matches!(pr.status, Status::Applied { .. }) => {
                locked(&self.granted).insert(key);
                return answer();
            }
            Some(pr) if pr.status == Status::Declined => return outcome(p, &pr.id, "declined", strings::AGENT_READ_DECLINED),
            Some(pr) => pr.id,
            None => self.file_held(&held, p, || to_value(proposals::propose_read(p, tool, id, by, now)))?.1,
        };
        drop(held);
        self.wait(p, key, &proposal_id, answer)
    }

    /// Polls the proposal every second until the person answers or `wait_limit` passes.
    fn wait(&self, p: &ServerPlaces, key: (ReadTool, String), id: &str, answer: impl Fn() -> Result<Value, Refusal>) -> Result<Value, Refusal> {
        let (limit, started) = (wait_limit(), Instant::now());
        loop {
            match proposals::load(&p.proposals, id, now_ms()).map(|found| found.status) {
                Some(Status::Applied { .. }) => {
                    locked(&self.granted).insert(key);
                    return answer();
                }
                Some(Status::Declined) => return outcome(p, id, "declined", strings::AGENT_READ_DECLINED),
                Some(Status::Expired) => return outcome(p, id, "expired", strings::AGENT_READ_EXPIRED),
                Some(Status::Waiting) => {}
                _ => return Err(Refusal::Unreadable),
            }
            let left = limit.saturating_sub(started.elapsed());
            if left.is_zero() {
                return outcome(p, id, "waiting", strings::AGENT_READ_WAITING);
            }
            std::thread::sleep(left.min(Duration::from_secs(1)));
        }
    }
}

/// `AGENT_WAIT`, or less where `HANGER_AGENT_WAIT_MS` says so. Hanger's own
/// mcp-config sets the server's environment and a model cannot, and the value
/// is clamped, so nothing here can lengthen a wait. For tests.
fn wait_limit() -> Duration {
    std::env::var("HANGER_AGENT_WAIT_MS").ok().and_then(|v| v.parse::<u64>().ok()).map_or(AGENT_WAIT, |ms| Duration::from_millis(ms).min(AGENT_WAIT))
}

/// A read's answer that is a state, not data: the proposal id and what to do next.
fn outcome(p: &ServerPlaces, id: &str, state: &str, note: &str) -> Result<Value, Refusal> {
    let (_, as_of_ms) = tools::scanned(p)?;
    Ok(json!({ "as_of_ms": as_of_ms, "result": { "id": id, "state": state, "note": note } }))
}
