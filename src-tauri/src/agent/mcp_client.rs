//! A small MCP client over the stdio of Hanger's own server, `<app> mcp --agent
//! <run-id>`: the child a provider run talks to now that no engine CLI sits
//! between them. Newline-delimited JSON-RPC, as rmcp's stdio transport frames it.
//!
//! The wire follows the MCP specification, revision 2025-11-25, read 2026-11-30:
//! lifecycle (`initialize`, then `notifications/initialized`, a timeout on every
//! request) at modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle
//! and `tools/list` and `tools/call` at .../2025-11-25/server/tools. The version
//! sent is that one, not rmcp's `LATEST` (2026-07-28): from 2026-07-28 on the
//! `initialize` handshake is gone, and this server still answers it.
//!
//! The child's environment is `HOME` and `PATH`; no `CLAUDE*` variable and no key
//! ever reaches it. Nothing here prints or logs, and errors are fixed codes: the
//! child's words are only ever a tool's reply.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};

use crate::engine_status::stream::{CancelToken, Group};
use crate::mcp_server::agent::AGENT_WAIT;

/// The newest revision with an `initialize` handshake, and the older ones the server also answers.
const SENT_VERSION: &str = "2025-11-25";
const KNOWN_VERSIONS: [&str; 4] = [SENT_VERSION, "2025-06-18", "2025-03-26", "2024-11-05"];

/// A read proposal waits up to `AGENT_WAIT` inside one call; the rest is the server's own work.
const SLACK: Duration = Duration::from_secs(15);

/// The longest reply line read, newline included. A tool's text is capped well under this
/// before it is a line, so a longer one is not a tool's answer.
const MAX_LINE: usize = 1024 * 1024;

/// Most `tools/list` pages followed; the server returns one.
const MAX_PAGES: usize = 16;

#[derive(Debug, Clone)]
pub struct McpTool {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

/// What a tool said. An error is still text the model can read and act on.
#[derive(Debug, Clone)]
pub struct ToolReply {
    pub text: String,
    pub is_error: bool,
}

pub struct McpChild {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
    timeout: Duration,
    cancel: CancelToken,
    /// Set once a request has failed and the child was killed: later requests fail at once.
    ended: bool,
    /// Kills the group on drop and clears `cancel`'s group id.
    _group: Group,
}

fn protocol() -> String {
    "mcp_protocol".into()
}

fn closed() -> String {
    "mcp_closed".into()
}

impl McpChild {
    /// Spawn the server for `run_id` in its own process group, registered on
    /// `cancel` so `kill_group` reaches it, and finish the handshake. Errors
    /// are codes: `mcp_start`, `mcp_closed`, `mcp_timeout`, `mcp_cancelled`
    /// and `mcp_protocol`.
    pub async fn start(app_exe: &Path, run_id: &str, real_home: &Path, path_env: &str, cancel: &CancelToken) -> Result<McpChild, String> {
        if !app_exe.is_absolute() {
            return Err("mcp_start".into());
        }
        let mut child = Command::new(app_exe)
            .args(["mcp", "--agent", run_id])
            .env_clear()
            .env("HOME", real_home)
            .env("PATH", path_env)
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|_| "mcp_start".to_string())?;
        let group = cancel.watch_group(child.id().map_or(0, |p| p as i32));
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err("mcp_start".into());
        };
        let mut me = McpChild {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            next_id: 1,
            timeout: AGENT_WAIT + SLACK,
            cancel: cancel.clone(),
            ended: false,
            _group: group,
        };
        let init = json!({
            "protocolVersion": SENT_VERSION,
            "capabilities": {},
            "clientInfo": { "name": "hanger-agent", "version": env!("CARGO_PKG_VERSION") }
        });
        let reply = me.request("initialize", init).await?;
        let agreed = reply["result"]["protocolVersion"].as_str().ok_or_else(protocol)?;
        if !KNOWN_VERSIONS.contains(&agreed) {
            return Err(protocol());
        }
        me.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).await?;
        Ok(me)
    }

    /// Cut the wait on each request, for a test that cannot spend two minutes.
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn pid(&self) -> Option<u32> {
        self.child.id()
    }

    pub async fn list_tools(&mut self) -> Result<Vec<McpTool>, String> {
        let mut tools = Vec::new();
        let mut params = json!({});
        for _ in 0..MAX_PAGES {
            let reply = self.request("tools/list", params).await?;
            let result = reply.get("result").ok_or_else(protocol)?;
            for t in result["tools"].as_array().ok_or_else(protocol)? {
                tools.push(McpTool {
                    name: t["name"].as_str().ok_or_else(protocol)?.to_string(),
                    description: t["description"].as_str().unwrap_or_default().to_string(),
                    input_schema: t["inputSchema"].clone(),
                });
            }
            match result["nextCursor"].as_str() {
                Some(cursor) => params = json!({ "cursor": cursor }),
                None => return Ok(tools),
            }
        }
        Err(protocol())
    }

    /// Call `name`. Both ways the server can refuse (a result with `isError`,
    /// and a JSON-RPC error such as an unknown tool) come back as a reply with
    /// `is_error` set; `Err` is only for a child that is gone, silent or not speaking MCP.
    pub async fn call(&mut self, name: &str, args: Value) -> Result<ToolReply, String> {
        let reply = self.request("tools/call", json!({ "name": name, "arguments": args })).await?;
        if let Some(error) = reply.get("error") {
            let text = error["message"].as_str().map_or_else(|| error.to_string(), str::to_string);
            return Ok(ToolReply { text, is_error: true });
        }
        let result = reply.get("result").ok_or_else(protocol)?;
        let texts: Vec<&str> = result["content"].as_array().into_iter().flatten().filter_map(|c| c["text"].as_str()).collect();
        let text = match (texts.is_empty(), result.get("structuredContent").filter(|v| !v.is_null())) {
            (true, Some(structured)) => structured.to_string(),
            _ => texts.join("\n"),
        };
        Ok(ToolReply { text, is_error: result["isError"].as_bool().unwrap_or(false) })
    }

    /// Send one request and wait for its answer, for at most `timeout`, ending
    /// early on `cancel`. Any failure ends the child: a stream that has lost
    /// track of a request cannot be trusted with the next one.
    async fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        if self.ended {
            return Err(closed());
        }
        let id = self.next_id;
        self.next_id += 1;
        let (timeout, mut cancel) = (self.timeout, self.cancel.clone());
        let out = tokio::select! {
            r = tokio::time::timeout(timeout, self.exchange(id, method, params)) => r.unwrap_or_else(|_| Err("mcp_timeout".into())),
            _ = cancel.cancelled() => Err("mcp_cancelled".into()),
        };
        if out.is_err() {
            self.end().await;
        }
        out
    }

    async fn exchange(&mut self, id: u64, method: &str, params: Value) -> Result<Value, String> {
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })).await?;
        let mut line = Vec::new();
        loop {
            line.clear();
            // One byte past the cap tells a line of exactly MAX_LINE from a longer one, without reading the rest of it.
            match (&mut self.stdout).take(MAX_LINE as u64 + 1).read_until(b'\n', &mut line).await {
                Ok(0) | Err(_) => return Err(closed()),
                Ok(_) if line.len() > MAX_LINE => return Err(protocol()),
                Ok(_) => {}
            }
            // Notifications and requests from the server carry a `method`; only our answer does not.
            if let Ok(message) = serde_json::from_slice::<Value>(&line) {
                if message.get("method").is_none() && message["id"] == id {
                    return Ok(message);
                }
            }
        }
    }

    async fn send(&mut self, message: &Value) -> Result<(), String> {
        let mut bytes = message.to_string().into_bytes();
        bytes.push(b'\n');
        self.stdin.write_all(&bytes).await.map_err(|_| closed())?;
        self.stdin.flush().await.map_err(|_| closed())
    }

    /// Kill the group and reap the leader, so nothing is left running or a zombie.
    async fn end(&mut self) {
        self.ended = true;
        self.cancel.kill_group();
        let _ = self.child.start_kill();
        let _ = self.child.wait().await;
    }
}
