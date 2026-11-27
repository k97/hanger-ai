//! A neutral entry for adding an MCP server. It carries variable names only,
//! never a literal env or header value, so nothing secret crosses IPC.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewServer {
    pub name: String,
    pub launch: Launch,
    pub env: Vec<EnvRef>,
    pub headers: Vec<HeaderRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Launch {
    Command { command: String, args: Vec<String> },
    Url { url: String, transport: UrlTransport },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UrlTransport {
    StreamableHttp,
    Sse,
}

/// `key` is what the server sees, `var` the user's shell variable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvRef {
    pub key: String,
    pub var: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeaderRef {
    pub name: String,
    pub var: String,
    pub scheme: HeaderScheme,
}

/// `Bearer` is allowed only on `Authorization`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeaderScheme {
    Bearer,
    Raw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryError {
    NameRefused,
    VarRefused,
    BearerNotAuthorization,
    EnvRenameUnsupported,
    UrlUnconfirmed,
    UrlTransportUnsupported,
    SourceHasValues,
    SecretInEntry,
    UrlHasCredentials,
    UnsupportedHost,
    /// Env on a URL server, or headers on a command server: nothing to hand them to.
    LaunchMismatch,
}

/// A name that must not become an argument. One that starts with `-` would
/// be read as an option.
pub fn name_is_refused(name: &str) -> bool {
    name.is_empty() || name.starts_with('-') || name.chars().any(char::is_control)
}

fn var_is_valid(var: &str) -> bool {
    let mut chars = var.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Names, variable spellings and the Bearer rule. Writes nothing.
pub fn check(server: &NewServer) -> Result<(), EntryError> {
    if name_is_refused(&server.name) {
        return Err(EntryError::NameRefused);
    }
    let mut vars = server.env.iter().map(|e| &e.var).chain(server.headers.iter().map(|h| &h.var));
    if vars.any(|v| !var_is_valid(v)) {
        return Err(EntryError::VarRefused);
    }
    let bad_bearer = server.headers.iter().any(|h| {
        h.scheme == HeaderScheme::Bearer && !h.name.eq_ignore_ascii_case("authorization")
    });
    if bad_bearer {
        return Err(EntryError::BearerNotAuthorization);
    }
    let mismatch = match server.launch {
        Launch::Url { .. } => !server.env.is_empty(),
        Launch::Command { .. } => !server.headers.is_empty(),
    };
    if mismatch {
        return Err(EntryError::LaunchMismatch);
    }
    Ok(())
}

/// The entry as the engine spells it. A JSON object for every host; Codex's
/// is turned into a TOML table by the writer. Gemini and Antigravity URL keys
/// (`httpUrl`, `serverUrl`) are not written: `dialect::server_from_json` reads
/// only `url`, so Hanger would show such an entry as unknown.
pub fn render(host_id: &str, server: &NewServer) -> Result<Value, EntryError> {
    check(server)?;
    let codex = match host_id {
        "claude-code" => false,
        "codex" => true,
        "gemini" | "antigravity" => {
            if matches!(server.launch, Launch::Url { .. }) {
                return Err(EntryError::UrlUnconfirmed);
            }
            false
        }
        _ => return Err(EntryError::UnsupportedHost),
    };
    let mut o = Map::new();
    match &server.launch {
        Launch::Command { command, args } => {
            o.insert("command".into(), json!(command));
            o.insert("args".into(), json!(args));
            if codex {
                if server.env.iter().any(|e| e.key != e.var) {
                    return Err(EntryError::EnvRenameUnsupported);
                }
                if !server.env.is_empty() {
                    o.insert("env_vars".into(), json!(server.env.iter().map(|e| &e.var).collect::<Vec<_>>()));
                }
            } else if !server.env.is_empty() {
                let env: Map<String, Value> =
                    server.env.iter().map(|e| (e.key.clone(), json!(format!("${{{}}}", e.var)))).collect();
                o.insert("env".into(), Value::Object(env));
            }
        }
        Launch::Url { url, transport } => {
            if codex {
                if *transport == UrlTransport::Sse {
                    return Err(EntryError::UrlTransportUnsupported);
                }
                o.insert("url".into(), json!(url));
                let mut env_headers = Map::new();
                for h in &server.headers {
                    if h.scheme == HeaderScheme::Bearer {
                        o.insert("bearer_token_env_var".into(), json!(h.var));
                    } else {
                        env_headers.insert(h.name.clone(), json!(h.var));
                    }
                }
                if !env_headers.is_empty() {
                    o.insert("env_http_headers".into(), Value::Object(env_headers));
                }
            } else {
                // `add-json` refuses a `url` with no `type`.
                let ty = if *transport == UrlTransport::Sse { "sse" } else { "http" };
                o.insert("type".into(), json!(ty));
                o.insert("url".into(), json!(url));
                let headers: Map<String, Value> = server
                    .headers
                    .iter()
                    .map(|h| {
                        let v = match h.scheme {
                            HeaderScheme::Bearer => format!("Bearer ${{{}}}", h.var),
                            HeaderScheme::Raw => format!("${{{}}}", h.var),
                        };
                        (h.name.clone(), json!(v))
                    })
                    .collect();
                if !headers.is_empty() {
                    o.insert("headers".into(), Value::Object(headers));
                }
            }
        }
    }
    Ok(Value::Object(o))
}
