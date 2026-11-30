//! Hanger's own MCP server: a stdio server inside the Hanger binary that the
//! user's engines launch as `<Hanger AI> mcp`, answering read-only questions
//! about the harness from Hanger's store and the engines' config files. It
//! writes only proposal files under `<data>/mcp/proposals`, which Hanger's
//! window approves or declines; it never writes an engine's config. Plan: `docs/plans/2026-11-27-hanger-mcp-server.md`.
//!
//! Nothing in this module prints: stdout carries only `rmcp`'s messages
//! (`mcp_server_tests.rs` → `the_server_module_never_prints`). It starts no
//! telemetry and touches nothing Tauri. Every string an engine sees is in
//! `strings`, signed off in `docs/plans/2026-11-27-hanger-mcp-server-naming-brief.md`.

pub mod agent;
pub mod approve;
pub mod limit;
pub mod places;
pub mod proposals;
pub(crate) mod strings;
pub mod tools;

use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation, JsonObject,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};
use serde_json::{json, Value};

use limit::RateLimit;
use places::ServerPlaces;
use tools::Refusal;

/// `Some` when `args[1]` is `mcp`, after serving until stdin closes; `None`
/// otherwise, and the app starts as usual.
pub fn run_from_args(args: &[String]) -> Option<ExitCode> {
    if args.get(1).map(String::as_str) != Some("mcp") {
        return None;
    }
    let places = places::server_places(&crate::scanner::get_home_dir());
    // `mcp --agent <run-id>`: Hanger's own agent. A bad run id or an unreadable scope never serves.
    let agent = if args.get(2).map(String::as_str) == Some("--agent") {
        match args.get(3).and_then(|id| agent::Agent::open(&places.agent_runs, id)) {
            Some(agent) => Some(Arc::new(agent)),
            None => return Some(ExitCode::FAILURE),
        }
    } else {
        None
    };
    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(rt) => rt,
        Err(_) => return Some(ExitCode::FAILURE),
    };
    Some(runtime.block_on(serve(places, agent)))
}

/// Serve the tools on stdin and stdout until stdin closes.
pub async fn serve_stdio() -> ExitCode {
    serve(places::server_places(&crate::scanner::get_home_dir()), None).await
}

async fn serve(places: ServerPlaces, agent: Option<Arc<agent::Agent>>) -> ExitCode {
    let server = HangerServer {
        places: Arc::new(places),
        limit: Arc::new(Mutex::new(RateLimit::new(30, Duration::from_secs(10)))),
        agent,
    };
    let Ok(running) = server.serve(rmcp::transport::stdio()).await else {
        return ExitCode::FAILURE;
    };
    match running.waiting().await {
        Ok(_) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

#[derive(Clone)]
struct HangerServer {
    places: Arc<ServerPlaces>,
    limit: Arc<Mutex<RateLimit>>,
    /// Set in agent mode, which dispatches through `agent::AGENT_SPECS`.
    agent: Option<Arc<agent::Agent>>,
}

/// One tool: its strings, the arguments it takes, and what it runs. The
/// schema, the argument check and the dispatch are all read from here.
struct Spec {
    text: strings::ToolText,
    /// Required string arguments.
    required: &'static [&'static str],
    /// String arguments limited to listed values: (argument, values).
    choices: &'static [(&'static str, &'static [&'static str])],
    /// Optional boolean arguments.
    flags: &'static [&'static str],
    /// Whether it takes the optional integer `limit`, from 1 to `MAX_LIMIT`.
    limit: bool,
    /// Runs on arguments that `fits` has passed, with the engine the client
    /// named itself as, if it is one Hanger has measured.
    run: fn(&ServerPlaces, &JsonObject, Option<&'static str>) -> Result<Value, Refusal>,
}

const MAX_LIMIT: u64 = 50;

fn text_arg(args: &JsonObject, key: &str) -> String {
    args.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

/// The thirteen tools, in the order `tools/list` returns them: the ten of phase 2, then three that propose adding and removing a server.
const TOOLS: [Spec; 13] = [
    Spec { text: strings::LIST_ENGINES, required: &[], limit: false, flags: &[], choices: &[], run: |p, _, _| to_value(tools::list_engines(p)) },
    Spec {
        text: strings::ENGINE_CONTEXT,
        required: &["engine_id"],
        limit: false,
        flags: &[],
        choices: &[],
        run: |p, a, _| to_value(tools::engine_context(p, &text_arg(a, "engine_id"))),
    },
    Spec {
        text: strings::FIND_ASSETS,
        required: &["query"],
        limit: true,
        flags: &[],
        choices: &[],
        // Omitted: the 50 the description promises at most.
        run: |p, a, _| {
            let limit = a.get("limit").and_then(Value::as_u64).unwrap_or(MAX_LIMIT) as usize;
            to_value(tools::find_assets(p, &text_arg(a, "query"), limit))
        },
    },
    Spec {
        text: strings::REACH,
        required: &["asset_id"],
        limit: false,
        flags: &[],
        choices: &[],
        run: |p, a, _| to_value(tools::reach(p, &text_arg(a, "asset_id"))),
    },
    Spec { text: strings::FINDINGS, required: &[], limit: false, flags: &[], choices: &[], run: |p, _, _| to_value(tools::findings(p)) },
    Spec {
        text: strings::PROPOSE_SERVER_SWITCH,
        required: &["engine_id", "key", "state"],
        limit: false,
        flags: &[],
        choices: ON_OFF,
        run: |p, a, by| {
            let (engine_id, key) = (text_arg(a, "engine_id"), text_arg(a, "key"));
            filed(proposals::propose_server(p, &engine_id, &key, is_on(a), by, now_ms()))
        },
    },
    Spec {
        text: strings::PROPOSE_SKILL_SWITCH,
        required: &["asset_id", "state"],
        limit: false,
        flags: &[],
        choices: ON_OFF,
        run: |p, a, by| filed(proposals::propose_skill(p, &text_arg(a, "asset_id"), is_on(a), by, now_ms())),
    },
    Spec {
        text: strings::PROPOSE_UNDO,
        required: &["proposal_id"],
        limit: false,
        flags: &[],
        choices: &[],
        run: |p, a, by| filed(proposals::propose_undo(p, &text_arg(a, "proposal_id"), by, now_ms())),
    },
    Spec {
        text: strings::PROPOSE_PRESET_LOAD,
        required: &["preset"],
        limit: false,
        flags: &["everything_else_off"],
        choices: &[],
        run: |p, a, by| {
            let off = a.get("everything_else_off").and_then(Value::as_bool).unwrap_or(false);
            filed(proposals::propose_profile(p, &text_arg(a, "preset"), off, by, now_ms()))
        },
    },
    Spec {
        text: strings::GET_PROPOSAL,
        required: &["proposal_id"],
        limit: false,
        flags: &[],
        choices: &[],
        run: |p, a, _| to_value(proposals::get_proposal(p, &text_arg(a, "proposal_id"), now_ms())),
    },
    Spec {
        text: strings::PROPOSE_SERVER_ADD,
        required: &["engine_id", "from_key"],
        limit: false,
        flags: &[],
        choices: &[],
        run: |p, a, by| filed(proposals::propose_add(p, &text_arg(a, "engine_id"), &text_arg(a, "from_key"), by, now_ms())),
    },
    Spec {
        text: strings::PROPOSE_SERVER_REMOVE,
        required: &["engine_id", "key"],
        limit: false,
        flags: &[],
        choices: &[],
        run: |p, a, by| filed(proposals::propose_remove(p, &text_arg(a, "engine_id"), &text_arg(a, "key"), by, now_ms())),
    },
    Spec {
        text: strings::PROPOSE_REGISTRY_ADD,
        required: &["engine_id", "registry_name", "version"],
        limit: false,
        flags: &[],
        choices: &[],
        run: |p, a, by| {
            let (engine_id, name, version) = (text_arg(a, "engine_id"), text_arg(a, "registry_name"), text_arg(a, "version"));
            filed(proposals::propose_registry_add(p, &engine_id, &name, &version, by, now_ms()))
        },
    },
];

const ON_OFF: &[(&str, &[&str])] = &[("state", &["on", "off"])];

/// `fits` has already limited `state` to on or off.
fn is_on(args: &JsonObject) -> bool {
    text_arg(args, "state") == "on"
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// A propose reply: the filed proposal, with the note that says nothing has changed.
fn filed(reply: Result<tools::Fresh<proposals::Filed>, Refusal>) -> Result<Value, Refusal> {
    let mut value = to_value(reply)?;
    value["result"]["note"] = json!(strings::PROPOSAL_FILED);
    Ok(value)
}

impl Spec {
    /// The tool's input schema: its string arguments required, `limit`
    /// bounded, nothing else accepted.
    fn schema(&self) -> JsonObject {
        let mut properties = serde_json::Map::new();
        for key in self.required {
            let schema = match self.choices.iter().find(|(k, _)| k == key) {
                Some((_, values)) => json!({ "type": "string", "enum": values }),
                None => json!({ "type": "string" }),
            };
            properties.insert(key.to_string(), schema);
        }
        for key in self.flags {
            properties.insert(key.to_string(), json!({ "type": "boolean" }));
        }
        if self.limit {
            properties.insert("limit".into(), json!({ "type": "integer", "minimum": 1, "maximum": MAX_LIMIT }));
        }
        let mut out = serde_json::Map::new();
        out.insert("type".into(), json!("object"));
        if !properties.is_empty() {
            out.insert("properties".into(), Value::Object(properties));
            out.insert("required".into(), json!(self.required));
        }
        out.insert("additionalProperties".into(), json!(false));
        out
    }

    /// Whether `args` fit the schema above.
    fn fits(&self, args: &JsonObject) -> bool {
        let known = |k: &str| self.required.contains(&k) || self.flags.contains(&k) || (self.limit && k == "limit");
        args.keys().all(|k| known(k))
            && self.required.iter().all(|k| args.get(*k).is_some_and(Value::is_string))
            && self.choices.iter().all(|(k, values)| args.get(*k).and_then(Value::as_str).is_some_and(|v| values.contains(&v)))
            && self.flags.iter().all(|k| args.get(*k).is_none_or(Value::is_boolean))
            && args.get("limit").is_none_or(|v| v.as_u64().is_some_and(|n| (1..=MAX_LIMIT).contains(&n)))
    }
}

fn refused(text: &str) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(text.to_string())])
}

impl ServerHandler for HangerServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("hanger", env!("CARGO_PKG_VERSION")))
            .with_instructions(if self.agent.is_some() { strings::AGENT_INSTRUCTIONS } else { strings::INSTRUCTIONS })
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let in_agent_order: Vec<&Spec> = match self.agent {
            Some(_) => agent::AGENT_TOOLS.iter().filter_map(|(n, _)| TOOLS.iter().find(|t| t.text.0 == *n)).collect(),
            None => TOOLS.iter().collect(),
        };
        let tools = in_agent_order
            .into_iter()
            .map(|t| {
                let (name, title, description, _) = t.text;
                // Agent mode drops out-of-scope matches from these two and says so.
                if self.agent.is_some() && matches!(name, "find_assets" | "findings") {
                    return Tool::new(name, format!("{description} {}", strings::AGENT_SCOPE_NOTE), t.schema())
                        .with_title(title)
                        .with_raw_output_schema(Arc::new(agent::outside_scope_schema()));
                }
                Tool::new(name, description, t.schema()).with_title(title)
            })
            .collect();
        Ok(ListToolsResult::with_all_items(tools))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let Some(spec) = TOOLS.iter().find(|t| t.text.0 == request.name && (self.agent.is_none() || agent::offers(t.text.0))) else {
            // The spec keeps an unknown tool a protocol error (round 34).
            let message = format!("Unknown tool: {}", tools::public_name(&request.name));
            return Err(ErrorData::invalid_params(message, None));
        };
        let args = request.arguments.unwrap_or_default();
        if !spec.fits(&args) {
            // An input error is a tool result, so the model can fix its call.
            return Ok(CallToolResponse::Complete(refused(spec.text.3)));
        }
        // shortcut: a lock poisoned by a panic keeps limiting; a panic here is a bug anyway.
        let allowed_now = self.limit.lock().unwrap_or_else(|e| e.into_inner()).allow(Instant::now());
        if !allowed_now {
            return Ok(CallToolResponse::Complete(refused(strings::refusal(Refusal::SlowDown))));
        }
        // A legacy client names itself once, at initialize; a modern one on
        // every request, in `_meta`, which rmcp moves into `context.meta` before the handler runs. Either name is the client's own word,
        // so only a measured one is kept (`engine_of_client`).
        let client = context.peer.peer_info().map(|i| i.client_info.name.clone()).or_else(|| context.meta.client_info().map(|i| i.name));
        let asked_by = if self.agent.is_some() { Some(proposals::AGENT_ASKER) } else { client.as_deref().and_then(proposals::engine_of_client) };
        let (places, run, agent, name) = (self.places.clone(), spec.run, self.agent.clone(), spec.text.0);
        let answer = tokio::task::spawn_blocking(move || match agent {
            Some(agent) => agent.run(name, &places, &args, asked_by),
            None => run(&places, &args, asked_by),
        })
            .await
            .unwrap_or(Err(Refusal::Unreadable));
        Ok(CallToolResponse::Complete(match answer {
            Ok(value) => CallToolResult::structured(value),
            Err(r) => refused(strings::refusal(r)),
        }))
    }
}

fn to_value<T: serde::Serialize>(reply: Result<T, Refusal>) -> Result<Value, Refusal> {
    reply.and_then(|r| serde_json::to_value(r).map_err(|_| Refusal::Unreadable))
}
