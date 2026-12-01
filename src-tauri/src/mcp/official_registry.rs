//! Client for the official MCP Registry (`/v0.1`). Reads records and maps one to
//! a `NewServer` pinned at an exact version. Nothing here carries response text
//! into an error or a result; a record is untrusted data.

use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::mcp::findings::{is_exact_version, unpinned_finding};
use crate::mcp::switch::entry::{name_is_refused, normalise_name, EnvRef, HeaderRef, HeaderScheme, Launch, NewServer, UrlTransport};

pub const REGISTRY_BASE: &str = "https://registry.modelcontextprotocol.io/v0.1";
pub const REGISTRY_TIMEOUT: Duration = Duration::from_secs(10);
const OFFICIAL: &str = "io.modelcontextprotocol.registry/official";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RegistryResult {
    pub registry_name: String,
    pub version: String,
    pub description: Option<String>,
    pub repository_url: Option<String>,
    pub published_at: Option<String>,
    /// "npm", "pypi", "remote", or the chosen package's own registry type.
    pub kind: String,
    pub refused: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RegistrySearch {
    pub results: Vec<RegistryResult>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryRefusal {
    NotActive,
    NotExactVersion,
    UnsupportedPackageType,
    NotStdio,
    NeedsRuntimeArgument,
    NothingToRun,
}

impl RegistryRefusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::NotActive => "not_active",
            Self::NotExactVersion => "not_exact_version",
            Self::UnsupportedPackageType => "unsupported_package_type",
            Self::NotStdio => "not_stdio",
            Self::NeedsRuntimeArgument => "needs_runtime_argument",
            Self::NothingToRun => "nothing_to_run",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryError {
    Unreachable,
    BadStatus,
    Unparseable,
}

impl RegistryError {
    pub fn code(self) -> &'static str {
        match self {
            Self::Unreachable => "registry_unreachable",
            Self::BadStatus => "registry_bad_status",
            Self::Unparseable => "registry_unparseable",
        }
    }
}

fn str_at<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn flag(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn meta(record: &Value) -> &Value {
    &record["_meta"][OFFICIAL]
}

/// The package or remote a record would run, by the fixed order npm, pypi, remote.
enum Chosen<'a> {
    Package(&'a Value),
    Remote(&'a Value),
}

fn choose(server: &Value) -> Result<Chosen<'_>, RegistryRefusal> {
    let packages = list(server, "packages");
    let of = |t: &str| packages.iter().find(|p| str_at(p, "registryType") == Some(t));
    if let Some(p) = of("npm").or_else(|| of("pypi")) {
        return Ok(Chosen::Package(p));
    }
    let remotes = list(server, "remotes");
    if packages.is_empty() {
        return remotes.first().map(Chosen::Remote).ok_or(RegistryRefusal::NothingToRun);
    }
    // Packages exist but none is npm or pypi: a usable remote still beats refusing.
    remotes.iter().find(|r| str_at(r, "url").is_some()).map(Chosen::Remote).ok_or(RegistryRefusal::UnsupportedPackageType)
}

/// Argv tokens for a runtime or package argument list. A required one with no `value`
/// (a `default` does not count) or a named one with no `name` cannot be written.
fn arg_tokens(args: &[Value]) -> Result<Vec<String>, RegistryRefusal> {
    let mut out = Vec::new();
    for a in args {
        let Some(value) = str_at(a, "value") else {
            if flag(a, "isRequired") {
                return Err(RegistryRefusal::NeedsRuntimeArgument);
            }
            continue;
        };
        if str_at(a, "type") == Some("named") {
            let name = str_at(a, "name").ok_or(RegistryRefusal::NeedsRuntimeArgument)?;
            out.push(if name.starts_with('-') { name.to_string() } else { format!("--{name}") });
        }
        out.push(value.to_string());
    }
    Ok(out)
}

fn env_var_name(name: &str) -> String {
    name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_uppercase() } else { '_' }).collect()
}

/// The server key a Registry name suggests: the last `/` segment that is not generic
/// (`mcp`, `server`, ...), so `com.githubcard/mcp` is `githubcard`, not `mcp`. A
/// namespace segment (the first) gives its last non-empty `.` label. Empty segments are
/// skipped. All generic: the last segment. A key `entry::name_is_refused` would refuse
/// (a `-x` label) falls back to the last non-empty segment. The result ends in
/// `entry::normalise_name`, so a Registry fill never lands a name the add refuses; when that leaves
/// nothing the name is empty and the add's own `NameRefused` stands.
pub fn suggested_name(registry_name: &str) -> String {
    const GENERIC: [&str; 6] = ["mcp", "server", "mcp-server", "mcp_server", "mcpserver", "server-mcp"];
    let segments: Vec<&str> = registry_name.split('/').filter(|s| !s.is_empty()).collect();
    let last = segments.last().copied().unwrap_or("");
    let pick = segments.iter().enumerate().rev().find(|(_, s)| !GENERIC.iter().any(|g| s.eq_ignore_ascii_case(g)));
    let key = match pick {
        Some((0, namespace)) => namespace.rsplit('.').find(|l| !l.is_empty()).unwrap_or(namespace),
        Some((_, segment)) => segment,
        None => last,
    };
    normalise_name(if name_is_refused(key) { last } else { key }).unwrap_or_default()
}

/// Map one registry record to an entry pinned at an exact version. Pure.
pub fn to_new_server(record: &Value) -> Result<NewServer, RegistryRefusal> {
    if str_at(meta(record), "status") != Some("active") {
        return Err(RegistryRefusal::NotActive);
    }
    let server = &record["server"];
    let name = suggested_name(str_at(server, "name").unwrap_or(""));
    match choose(server)? {
        Chosen::Package(p) => {
            let ident = str_at(p, "identifier").unwrap_or("");
            let version = str_at(p, "version").unwrap_or("");
            if !is_exact_version(version) {
                return Err(RegistryRefusal::NotExactVersion);
            }
            if p["transport"]["type"].as_str() != Some("stdio") {
                return Err(RegistryRefusal::NotStdio);
            }
            let npm = str_at(p, "registryType") == Some("npm");
            let mut runtime = list(p, "runtimeArguments").to_vec();
            if npm {
                // npx gets its own `-y` below; a registry-supplied one is not repeated.
                runtime.retain(|a| !(str_at(a, "type") == Some("positional") && str_at(a, "value") == Some("-y")));
            }
            let mut args: Vec<String> = if npm { vec!["-y".into()] } else { vec![] };
            args.extend(arg_tokens(&runtime)?);
            args.push(if npm { format!("{ident}@{version}") } else { format!("{ident}=={version}") });
            args.extend(arg_tokens(list(p, "packageArguments"))?);
            let command = if npm { "npx" } else { "uvx" };
            // A runtime argument such as `--package` can re-point what runs; the pin must hold for it.
            if unpinned_finding(command, &args).is_some() {
                return Err(RegistryRefusal::NotExactVersion);
            }
            let env = list(p, "environmentVariables")
                .iter()
                .filter(|e| flag(e, "isRequired") || flag(e, "isSecret"))
                .filter_map(|e| str_at(e, "name"))
                .map(|n| EnvRef { key: n.into(), var: n.into() })
                .collect();
            Ok(NewServer { name, launch: Launch::Command { command: command.into(), args }, env, headers: vec![] })
        }
        Chosen::Remote(r) => {
            let transport = match str_at(r, "type") {
                Some("streamable-http") => UrlTransport::StreamableHttp,
                Some("sse") => UrlTransport::Sse,
                _ => return Err(RegistryRefusal::UnsupportedPackageType),
            };
            let headers = list(r, "headers")
                .iter()
                .filter(|h| flag(h, "isRequired") || flag(h, "isSecret"))
                .filter_map(|h| str_at(h, "name"))
                .map(|n| HeaderRef { name: n.into(), var: env_var_name(n), scheme: HeaderScheme::Raw })
                .collect();
            let url = str_at(r, "url").ok_or(RegistryRefusal::NothingToRun)?.to_string();
            if url.contains('{') {
                return Err(RegistryRefusal::NeedsRuntimeArgument);
            }
            Ok(NewServer { name, launch: Launch::Url { url, transport }, env: vec![], headers })
        }
    }
}

fn result_of(record: &Value) -> RegistryResult {
    let s = &record["server"];
    let kind = match choose(s) {
        Ok(Chosen::Remote(_)) | Err(RegistryRefusal::NothingToRun) => "remote".to_string(),
        Ok(Chosen::Package(p)) => str_at(p, "registryType").unwrap_or("").to_string(),
        Err(_) => list(s, "packages").first().and_then(|p| str_at(p, "registryType")).unwrap_or("").to_string(),
    };
    RegistryResult {
        registry_name: str_at(s, "name").unwrap_or("").to_string(),
        version: str_at(s, "version").unwrap_or("").to_string(),
        description: str_at(s, "description").map(str::to_string),
        repository_url: str_at(&s["repository"], "url").map(str::to_string),
        published_at: str_at(meta(record), "publishedAt").map(str::to_string),
        kind,
        refused: to_new_server(record).err().map(RegistryRefusal::code),
    }
}

async fn get_json(url: reqwest::Url, timeout: Duration) -> Result<Value, RegistryError> {
    let client = reqwest::Client::builder().user_agent("Hanger").timeout(timeout).build().map_err(|_| RegistryError::Unreachable)?;
    let resp = client.get(url).send().await.map_err(|_| RegistryError::Unreachable)?;
    if !resp.status().is_success() {
        return Err(RegistryError::BadStatus);
    }
    // A body that stalls or breaks mid-read is the network's fault, not the parser's.
    let bytes = resp.bytes().await.map_err(|_| RegistryError::Unreachable)?;
    serde_json::from_slice(&bytes).map_err(|_| RegistryError::Unparseable)
}

fn parse_base(base: &str) -> Result<reqwest::Url, RegistryError> {
    reqwest::Url::parse(base).map_err(|_| RegistryError::Unreachable)
}

#[doc(hidden)]
pub async fn search_within(base: &str, query: &str, cursor: Option<&str>, timeout: Duration) -> Result<RegistrySearch, RegistryError> {
    let mut url = parse_base(base)?;
    url.path_segments_mut().map_err(|_| RegistryError::Unreachable)?.pop_if_empty().push("servers");
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("search", query).append_pair("version", "latest").append_pair("limit", "30");
        if let Some(c) = cursor {
            q.append_pair("cursor", c);
        }
    }
    let page = get_json(url, timeout).await?;
    let servers = page.get("servers").and_then(Value::as_array).ok_or(RegistryError::Unparseable)?;
    Ok(RegistrySearch {
        results: servers.iter().filter(|r| str_at(meta(r), "status") == Some("active")).map(result_of).collect(),
        next_cursor: str_at(&page["metadata"], "nextCursor").map(str::to_string),
    })
}

pub async fn search(base: &str, query: &str, cursor: Option<&str>) -> Result<RegistrySearch, RegistryError> {
    search_within(base, query, cursor, REGISTRY_TIMEOUT).await
}

#[doc(hidden)]
pub async fn entry_within(base: &str, registry_name: &str, version: &str, timeout: Duration) -> Result<Result<NewServer, RegistryRefusal>, RegistryError> {
    let mut url = parse_base(base)?;
    url.path_segments_mut().map_err(|_| RegistryError::Unreachable)?.pop_if_empty().extend(["servers", registry_name, "versions", version]);
    Ok(to_new_server(&get_json(url, timeout).await?))
}

pub async fn entry(base: &str, registry_name: &str, version: &str) -> Result<Result<NewServer, RegistryRefusal>, RegistryError> {
    entry_within(base, registry_name, version, REGISTRY_TIMEOUT).await
}
