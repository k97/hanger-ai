//! A neutral entry for adding an MCP server. It carries variable names only,
//! never a literal env or header value, so nothing secret crosses IPC.

use serde::{Deserialize, Serialize};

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
    let vars = server.env.iter().map(|e| &e.var).chain(server.headers.iter().map(|h| &h.var));
    if vars.into_iter().any(|v| !var_is_valid(v)) {
        return Err(EntryError::VarRefused);
    }
    let bad_bearer = server.headers.iter().any(|h| {
        h.scheme == HeaderScheme::Bearer && !h.name.eq_ignore_ascii_case("authorization")
    });
    if bad_bearer {
        return Err(EntryError::BearerNotAuthorization);
    }
    Ok(())
}
