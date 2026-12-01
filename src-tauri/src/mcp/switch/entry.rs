//! A neutral entry for adding an MCP server. It carries variable names only,
//! never a literal env or header value, so nothing secret crosses IPC.

use serde::{Deserialize, Serialize};
use crate::mcp::findings::{bare_ref_name, matches_value_pattern, var_is_valid, LaunchRefusal};
use crate::mcp::registry::{expands_bare_ref, Dialect};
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
    /// A URL with a query or a fragment, either of which can carry a credential.
    UrlHasQuery,
    UnsupportedHost,
    /// A `${input:id}` reference: VS Code asks the person for the value when it runs, and no other engine does.
    InputReference,
    /// The entry's shape is not one Hanger can copy (env on a URL server, headers on a command server, a value it cannot read whole).
    LaunchMismatch,
    /// An env `key` or a header `name` that is empty or not spelt as a variable or a header name is.
    /// Nothing returns it until `check` reads those fields.
    KeyRefused,
    /// A field over its cap (`check`'s caps). Nothing returns it until `check` reads the caps.
    InputTooLarge,
}

/// A name that must not become an argument. One that starts with `-` would
/// be read as an option.
pub fn name_is_refused(name: &str) -> bool {
    name.is_empty() || name.starts_with('-') || name.chars().any(char::is_control)
}

/// The pattern a server name must match when it is added: `[a-z0-9][a-z0-9_-]{0,63}`, an explicit ASCII
/// class (never `\w`, which matches letters of other scripts), and not `constructor` or `prototype`.
/// Adds only: `name_is_refused` stays as it is, because switching and removing act on servers that
/// already exist under any name.
pub const NAME_RULE: &str = "[a-z0-9][a-z0-9_-]{0,63}";

/// Whether `name` breaks `NAME_RULE`. Stub: the rule lands with the next commit; until then it is
/// `name_is_refused`'s.
pub fn add_name_refused(name: &str) -> bool {
    name_is_refused(name)
}

/// A name the add path accepts, made from `raw`, or `None` when nothing is left. Stub: the rule lands
/// with the next commit; until then it hands `raw` back.
pub fn normalise_name(raw: &str) -> Option<String> {
    Some(raw.to_string())
}

/// A variable name Hanger will write or copy: a valid spelling that is not shaped like a credential.
/// `AKIA` and sixteen capitals, or `ghp_` and 24 letters, is a legal spelling and a pasted token.
fn var_name(v: &str) -> Result<(), EntryError> {
    if !var_is_valid(v) {
        return Err(EntryError::VarRefused);
    }
    if matches_value_pattern(v) {
        return Err(EntryError::SecretInEntry);
    }
    Ok(())
}

/// Names, variable spellings and the Bearer rule. Writes nothing.
pub fn check(server: &NewServer) -> Result<(), EntryError> {
    if name_is_refused(&server.name) {
        return Err(EntryError::NameRefused);
    }
    for v in server.env.iter().map(|e| &e.var).chain(server.headers.iter().map(|h| &h.var)) {
        var_name(v)?;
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

/// Backend-only and never serialised: the source's literal env and header
/// values the detector finds nothing in. It derives no `Serialize` on purpose.
#[derive(Debug, Default)]
pub struct Literals {
    pub env: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
}

/// `${NAME}`, `${NAME:-}` or VS Code's `${env:NAME}`, or `$NAME` where the source engine expands it
/// (`bare_ok`), with NAME a valid variable spelling. A bare `$NAME` from an engine that does not expand it is a literal, so the detector judges it.
/// Padding is trimmed, as `findings::is_placeholder` does for the scan, so both read a value alike.
/// A value shaped like a credential is a literal, as on the scan, where the value patterns win.
fn reference(v: &str, bare_ok: bool) -> Option<&str> {
    let v = v.trim();
    if matches_value_pattern(v) {
        return None;
    }
    match v.strip_prefix("${") {
        // `${NAME:-}`: an empty default carries no value, so it is a reference to NAME. `${env:NAME}` is the
        // same reference spelled for VS Code; an `env:` form takes no default.
        Some(rest) => {
            let n = rest.strip_suffix('}')?;
            let n = n.strip_prefix("env:").unwrap_or_else(|| n.strip_suffix(":-").unwrap_or(n));
            var_is_valid(n).then_some(n)
        }
        None => bare_ok.then(|| bare_ref_name(v)).flatten(),
    }
}

/// Whether `v` holds a `${input:...}` reference, which only VS Code resolves. `${input:-x}` and the
/// other shell operators (`+` `=` `?`) are a variable named `input` with a default, not a reference.
fn has_input_reference(v: &str) -> bool {
    v.match_indices("${input:").any(|(i, m)| !matches!(v[i + m.len()..].chars().next(), Some('-' | '+' | '=' | '?')))
}

/// The token after a leading `Bearer` and the whitespace that follows it, as the scan reads it
/// (`findings::BEARER` takes `bearer\s+`), so a tab separates as a space does.
fn bearer_rest(v: &str) -> Option<&str> {
    let (word, rest) = (v.get(..6)?, &v[6..]);
    (word.eq_ignore_ascii_case("bearer") && rest.starts_with(char::is_whitespace)).then(|| rest.trim())
}

/// A table's values as text. A number or bool is carried as its JSON text;
/// null, an array or an object is not a value Hanger can copy, and a table
/// that is present but not an object is refused rather than ignored. A value
/// with an input reference in it is refused too: it would be written as text.
fn pairs(v: Option<&Value>) -> Result<Vec<(String, String)>, EntryError> {
    let map = match v {
        None => return Ok(vec![]),
        Some(Value::Object(m)) => m,
        Some(_) => return Err(EntryError::LaunchMismatch),
    };
    map.iter()
        .map(|(k, v)| match v {
            Value::String(s) if has_input_reference(s) => Err(EntryError::InputReference),
            Value::String(s) => Ok((k.clone(), s.clone())),
            Value::Number(_) | Value::Bool(_) => Ok((k.clone(), v.to_string())),
            _ => Err(EntryError::LaunchMismatch),
        })
        .collect()
}

fn opt_str<'a>(entry: &'a Value, key: &str) -> Result<Option<&'a str>, EntryError> {
    match entry.get(key) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        Some(_) => Err(EntryError::LaunchMismatch),
    }
}

/// `findings::launch_is_secret` as an `EntryError`: the one check a launch passes
/// before it is copied or written.
pub fn refuse_launch(command: &str, args: &[String], url: Option<&str>) -> Result<(), EntryError> {
    match crate::mcp::findings::launch_is_secret(command, args, url) {
        None => Ok(()),
        Some(LaunchRefusal::Secret) => Err(EntryError::SecretInEntry),
        Some(LaunchRefusal::UrlQuery) => Err(EntryError::UrlHasQuery),
        Some(LaunchRefusal::UrlCredentials) => Err(EntryError::UrlHasCredentials),
        Some(LaunchRefusal::UrlUnreadable) => Err(EntryError::LaunchMismatch),
    }
}

/// `refuse_launch` for a form's launch.
pub fn refuse_new_launch(launch: &Launch) -> Result<(), EntryError> {
    match launch {
        Launch::Command { command, args } => refuse_launch(command, args, None),
        Launch::Url { url, .. } => refuse_launch("", &[], Some(url)),
    }
}

/// Refuse what must never be copied: URL credentials, a query or fragment,
/// then any secret the launch's arguments or URL carry. Returns the launch.
fn read_launch(entry: &Value) -> Result<Launch, EntryError> {
    let args: Vec<String> = match entry.get("args") {
        None => vec![],
        Some(Value::Array(a)) => a
            .iter()
            .map(|a| a.as_str().map(String::from).ok_or(EntryError::LaunchMismatch))
            .collect::<Result<_, _>>()?,
        Some(_) => return Err(EntryError::LaunchMismatch),
    };
    let command = opt_str(entry, "command")?;
    let url = opt_str(entry, "url")?;
    if args.iter().map(String::as_str).chain(command).chain(url).any(has_input_reference) {
        return Err(EntryError::InputReference);
    }
    refuse_launch(command.unwrap_or(""), &args, url)?;
    let launch = match (command, url) {
        (Some(c), _) => Launch::Command { command: c.into(), args },
        (None, Some(u)) => {
            let sse = entry.get("type").and_then(Value::as_str) == Some("sse");
            Launch::Url { url: u.into(), transport: if sse { UrlTransport::Sse } else { UrlTransport::StreamableHttp } }
        }
        // Neither a command nor a URL: nothing to launch.
        (None, None) => return Err(EntryError::LaunchMismatch),
    };
    Ok(launch)
}

/// The entry's references and its literal values, split. `host_id` is the engine whose file it came from.
fn split(entry: &Value, dialect: Dialect, host_id: &str) -> Result<(NewServer, Literals), EntryError> {
    let bare_ok = expands_bare_ref(host_id);
    let codex = match dialect {
        Dialect::McpServers => false,
        Dialect::CodexToml => true,
        _ => return Err(EntryError::UnsupportedHost),
    };
    let launch = read_launch(entry)?;
    let (mut env, mut headers, mut lits) = (vec![], vec![], Literals::default());
    if codex {
        let vars = match entry.get("env_vars") {
            None => &[][..],
            Some(Value::Array(a)) => a,
            Some(_) => return Err(EntryError::LaunchMismatch),
        };
        for v in vars {
            let v = v.as_str().ok_or(EntryError::LaunchMismatch)?;
            var_name(v)?;
            env.push(EnvRef { key: v.into(), var: v.into() });
        }
        if let Some(b) = opt_str(entry, "bearer_token_env_var")? {
            var_name(b)?;
            headers.push(HeaderRef { name: "Authorization".into(), var: b.into(), scheme: HeaderScheme::Bearer });
        }
        // Each value names a variable, so only a string will do.
        if entry.get("env_http_headers").and_then(Value::as_object).is_some_and(|m| m.values().any(|v| !v.is_string())) {
            return Err(EntryError::LaunchMismatch);
        }
        for (n, v) in pairs(entry.get("env_http_headers"))? {
            var_name(&v)?;
            headers.push(HeaderRef { name: n, var: v, scheme: HeaderScheme::Raw });
        }
        // Codex does not expand references in `env` or `http_headers`.
        lits.env.extend(pairs(entry.get("env"))?);
        lits.headers.extend(pairs(entry.get("http_headers"))?);
    } else {
        for (k, v) in pairs(entry.get("env"))? {
            match reference(&v, bare_ok) {
                Some(var) => env.push(EnvRef { key: k, var: var.into() }),
                None => lits.env.push((k, v)),
            }
        }
        for (n, v) in pairs(entry.get("headers"))? {
            let bearer = n.eq_ignore_ascii_case("authorization").then(|| bearer_rest(&v)).flatten();
            let parsed = match bearer.and_then(|t| reference(t, bare_ok)) {
                Some(r) => Some((r, HeaderScheme::Bearer)),
                None => reference(&v, bare_ok).map(|r| (r, HeaderScheme::Raw)),
            };
            match parsed {
                Some((var, scheme)) => headers.push(HeaderRef { name: n, var: var.into(), scheme }),
                None => lits.headers.push((n, v)),
            }
        }
    }
    Ok((NewServer { name: String::new(), launch, env, headers }, lits))
}

/// An existing entry as a copy source: references kept, literals dropped.
/// `name` is empty for the caller to fill, so this does not call `check`.
pub fn from_entry(entry: &Value, dialect: Dialect, host_id: &str) -> Result<NewServer, EntryError> {
    split(entry, dialect, host_id).map(|(s, _)| s)
}

/// The literal env and header values `from_entry` dropped, once the detector
/// finds nothing in them.
pub fn literals_of(entry: &Value, dialect: Dialect, host_id: &str) -> Result<Literals, EntryError> {
    let (_, lits) = split(entry, dialect, host_id)?;
    let pairs = lits.env.iter().chain(&lits.headers).map(|(k, v)| (k.as_str(), v.as_str()));
    if !crate::mcp::findings::secret_findings(pairs).is_empty() {
        return Err(EntryError::SecretInEntry);
    }
    Ok(lits)
}
