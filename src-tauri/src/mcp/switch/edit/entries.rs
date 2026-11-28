//! Add and remove one server's entry in a config file's text, and leave the
//! rest of the file as written. Pure text in, text out, like `edit` itself.
//!
//! JSON and JSONC go through `jsonc_parser::cst`, TOML through `toml_edit`;
//! neither re-serialises, so comments, spacing and key order survive. Adding
//! then removing the same name gives the original bytes back.
//!
//! Known limit of `jsonc-parser`: where it inserts into an object that holds
//! blank lines between its properties, the new property lands against the
//! formatting it measures from the neighbouring lines, not the blank ones.
//! The bytes outside the insert are untouched; the new entry's own spacing
//! may differ from what a hand edit would pick.
//!
//! Errors carry locators only, never file text (see `EditError`).

use jsonc_parser::cst::{CstInputValue, CstObject, CstObjectProp};
use serde_json::Value as Json;
use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, TableLike, Value};

use super::{last_prop, parse_json, parse_toml, props_named, toml_declared, toml_text, EditError, JSONC};
use crate::mcp::registry::Dialect;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryEditError {
    /// The name is already declared (in either Codex spelling, or as a JSON key).
    AlreadyThere,
    /// No declaration of the name.
    NotFound,
    /// A locator, or one of this module's fixed sentences. Never file text.
    Unparseable(String),
    UnsupportedDialect,
}

impl From<EditError> for EntryEditError {
    fn from(e: EditError) -> Self {
        match e {
            EditError::NotFound => Self::NotFound,
            EditError::Unparseable(s) => Self::Unparseable(s),
            EditError::UnsupportedDialect => Self::UnsupportedDialect,
        }
    }
}

const NOT_AN_OBJECT: &str = "the file or its server map is not an object or a table";
const NOT_REPRESENTABLE: &str = "the entry holds a value this file format cannot write";

enum Format {
    Json(&'static str),
    Toml,
}

/// The keys repeat `edit::format_of`'s.
fn format_of(dialect: Dialect) -> Result<Format, EntryEditError> {
    match dialect {
        Dialect::McpServers => Ok(Format::Json("mcpServers")),
        Dialect::VsCodeServers => Ok(Format::Json("servers")),
        Dialect::OpenCodeMcp => Ok(Format::Json("mcp")),
        Dialect::ZedContextServers => Ok(Format::Json("context_servers")),
        Dialect::AmpSettingsKey => Ok(Format::Json("amp.mcpServers")),
        Dialect::CodexToml => Ok(Format::Toml),
        Dialect::ClaudeJson | Dialect::ClaudeAiConnectors | Dialect::Unsupported => {
            Err(EntryEditError::UnsupportedDialect)
        }
    }
}

/// `entry` added as `name`. `body` is `None` when the file does not exist yet.
pub fn add_server(
    body: Option<&str>,
    dialect: Dialect,
    name: &str,
    entry: &Json,
) -> Result<String, EntryEditError> {
    // A file holding only whitespace is no file: it parses as nothing.
    let body = body.filter(|text| !text.trim().is_empty());
    match format_of(dialect)? {
        Format::Json(key) => json_add(body.unwrap_or("{}"), key, name, entry),
        Format::Toml => toml_add(body.unwrap_or(""), name, entry),
    }
}

/// Every declaration of `name` taken out.
pub fn remove_server(body: &str, dialect: Dialect, name: &str) -> Result<String, EntryEditError> {
    match format_of(dialect)? {
        Format::Json(key) => json_remove(body, key, name),
        Format::Toml => toml_remove(body, name),
    }
}

/// The entry as JSON, for copying it elsewhere. The last declaration wins.
pub fn entry_of(body: &str, dialect: Dialect, name: &str) -> Result<Json, EntryEditError> {
    match format_of(dialect)? {
        Format::Json(key) => {
            // Parse with the editor first so a bad file reports a locator, then read
            // the values the way the reader does; serde_json keeps a repeated key's last.
            parse_json(body, &JSONC)?;
            let root: Json = serde_json::from_str(&crate::mcp::dialect::strip_jsonc(body))
                .map_err(|_| EntryEditError::Unparseable(NOT_AN_OBJECT.to_string()))?;
            root.get(key).and_then(|m| m.get(name)).cloned().ok_or(EntryEditError::NotFound)
        }
        Format::Toml => {
            let doc = parse_toml(body)?;
            let found = toml_declared(&doc, "mcp_servers", name)
                .or_else(|| toml_declared(&doc, "tools", name))
                .ok_or(EntryEditError::NotFound)?;
            Ok(table_json(found))
        }
    }
}

// --- JSON -------------------------------------------------------------------

fn server_map(root: &Option<CstObject>, key: &str) -> Result<Option<CstObject>, EntryEditError> {
    let bad = || EntryEditError::Unparseable(NOT_AN_OBJECT.to_string());
    let root = root.as_ref().ok_or_else(bad)?;
    match last_prop(root, key) {
        None => Ok(None),
        Some(prop) => prop.object_value().map(Some).ok_or_else(bad),
    }
}

fn to_input(v: &Json) -> CstInputValue {
    match v {
        Json::Null => CstInputValue::Null,
        Json::Bool(b) => CstInputValue::Bool(*b),
        Json::Number(n) => CstInputValue::Number(n.to_string()),
        Json::String(s) => CstInputValue::String(s.clone()),
        Json::Array(a) => CstInputValue::Array(a.iter().map(to_input).collect()),
        Json::Object(o) => CstInputValue::Object(o.iter().map(|(k, v)| (k.clone(), to_input(v))).collect()),
    }
}

fn json_add(body: &str, key: &str, name: &str, entry: &Json) -> Result<String, EntryEditError> {
    let root = parse_json(body, &JSONC)?;
    let file = root.object_value();
    if let Some(servers) = server_map(&file, key)? {
        if !props_named(&servers, name).is_empty() {
            return Err(EntryEditError::AlreadyThere);
        }
        servers.append(name, to_input(entry));
    } else {
        let servers = file
            .and_then(|f| f.object_value_or_create(key))
            .ok_or_else(|| EntryEditError::Unparseable(NOT_AN_OBJECT.to_string()))?;
        servers.append(name, to_input(entry));
    }
    Ok(root.to_string())
}

fn json_remove(body: &str, key: &str, name: &str) -> Result<String, EntryEditError> {
    let root = parse_json(body, &JSONC)?;
    let servers = server_map(&root.object_value(), key)?.ok_or(EntryEditError::NotFound)?;
    let held = props_named(&servers, name);
    if held.is_empty() {
        return Err(EntryEditError::NotFound);
    }
    held.into_iter().for_each(CstObjectProp::remove);
    Ok(root.to_string())
}

// --- Codex TOML -------------------------------------------------------------

fn to_toml(v: &Json) -> Result<Value, EntryEditError> {
    let bad = || EntryEditError::Unparseable(NOT_REPRESENTABLE.to_string());
    Ok(match v {
        Json::Null => return Err(bad()),
        Json::Bool(b) => Value::from(*b),
        Json::Number(n) => match n.as_i64() {
            Some(i) => Value::from(i),
            None => Value::from(n.as_f64().ok_or_else(bad)?),
        },
        Json::String(s) => Value::from(s.as_str()),
        Json::Array(a) => Value::Array(a.iter().map(to_toml).collect::<Result<Array, _>>()?),
        Json::Object(o) => {
            let mut t = InlineTable::new();
            for (k, v) in o {
                t.insert(k, to_toml(v)?);
            }
            Value::InlineTable(t)
        }
    })
}

fn value_json(v: &Value) -> Json {
    match v {
        Value::String(s) => Json::from(s.value().as_str()),
        Value::Integer(i) => Json::from(*i.value()),
        Value::Float(f) => Json::from(*f.value()),
        Value::Boolean(b) => Json::from(*b.value()),
        Value::Datetime(d) => Json::from(d.value().to_string()),
        Value::Array(a) => Json::Array(a.iter().map(value_json).collect()),
        Value::InlineTable(t) => table_json(t),
    }
}

fn table_json(t: &dyn TableLike) -> Json {
    Json::Object(
        t.iter()
            .map(|(k, item)| {
                let v = match item {
                    Item::Value(v) => value_json(v),
                    other => other.as_table_like().map_or(Json::Null, table_json),
                };
                (k.to_string(), v)
            })
            .collect(),
    )
}

fn toml_add(body: &str, name: &str, entry: &Json) -> Result<String, EntryEditError> {
    let mut doc = parse_toml(body)?;
    if ["mcp_servers", "tools"].iter().any(|t| toml_declared(&doc, t, name).is_some()) {
        return Err(EntryEditError::AlreadyThere);
    }
    let Json::Object(fields) = entry else {
        return Err(EntryEditError::Unparseable(NOT_REPRESENTABLE.to_string()));
    };
    let mut table = Table::new();
    for (k, v) in fields {
        table.insert(k, Item::Value(to_toml(v)?));
    }
    if doc.get("mcp_servers").is_none() {
        let mut parent = Table::new();
        parent.set_implicit(true);
        doc.insert("mcp_servers", Item::Table(parent));
    }
    doc["mcp_servers"]
        .as_table_like_mut()
        .ok_or_else(|| EntryEditError::Unparseable(NOT_AN_OBJECT.to_string()))?
        .insert(name, Item::Table(table));
    // A new file ends in a newline; `toml_text` would take it off an empty body.
    Ok(if body.is_empty() { doc.to_string() } else { toml_text(&doc, body) })
}

fn toml_remove(body: &str, name: &str) -> Result<String, EntryEditError> {
    let mut doc: DocumentMut = parse_toml(body)?;
    let mut found = false;
    for table in ["mcp_servers", "tools"] {
        if toml_declared(&doc, table, name).is_some() {
            found = true;
            if let Some(t) = doc.get_mut(table).and_then(Item::as_table_like_mut) {
                t.remove(name);
            }
        }
    }
    if !found {
        return Err(EntryEditError::NotFound);
    }
    Ok(toml_text(&doc, body))
}
