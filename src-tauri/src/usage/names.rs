//! Which asset names a recorded call name stands for. A doubtful match counts: a false "unused" is the costly error.

use std::path::Path;

pub struct KnownServer {
    pub name: String,
    pub connector: bool,
    pub plugin: bool,
}

pub fn skill_aliases(name: &str, dir: &Path, link_names: &[String]) -> Vec<String> {
    let folder = dir.file_name().map(|f| f.to_string_lossy().into_owned());
    std::iter::once(name.to_string()).chain(folder).chain(link_names.iter().cloned()).collect()
}

pub fn skill_match(call: &str, aliases: &[String]) -> bool {
    // The ':' form covers `plugin:name` and a nested `apps/web:deploy`.
    aliases.iter().any(|a| call.strip_suffix(a.as_str()).is_some_and(|rest| rest.is_empty() || rest.ends_with(':')))
}

/// A server name as it is spelled inside a tool call.
pub fn namespace(server: &str) -> String {
    server.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect()
}

pub fn claude_mcp_servers(call_server: &str, call_tool: &str, known: &[KnownServer]) -> Vec<usize> {
    // The call was stored split at its first "__", which a namespace may itself hold.
    let call = format!("{call_server}__{call_tool}");
    matching(known, |k| {
        let ns = namespace(&k.name);
        call.starts_with(&format!("{ns}__"))
            || (k.connector && connector_ids(&ns).iter().any(|id| call.starts_with(&format!("{id}__"))))
            // On the whole call: a "__" in the plugin's name or the server's moves the split.
            || (k.plugin && call.starts_with("plugin_") && call.contains(&format!("_{ns}__")))
    })
}

/// Both spellings of a connector's id: Claude Code also collapses its runs of "_" and trims the end.
fn connector_ids(ns: &str) -> [String; 2] {
    let id = format!("claude_ai_{ns}");
    let collapsed = id.split('_').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("_");
    [id, collapsed]
}

pub fn codex_mcp_servers(call_server: &str, known: &[KnownServer]) -> Vec<usize> {
    matching(known, |k| call_server == k.name || call_server == namespace(&k.name))
}

fn matching(known: &[KnownServer], is_match: impl Fn(&KnownServer) -> bool) -> Vec<usize> {
    known.iter().enumerate().filter(|(_, k)| is_match(k)).map(|(i, _)| i).collect()
}

fn frontmatter(content: &str) -> Option<serde_yaml::Value> {
    let trimmed = content.trim();
    let parts: Vec<&str> = trimmed.split("---").collect();
    if !trimmed.starts_with("---") || parts.len() < 3 {
        return None;
    }
    serde_yaml::from_str(parts[1]).ok()
}

/// The `name` field of a file's frontmatter as it reads now: the store keeps the name it first saw.
pub fn frontmatter_name(content: &str) -> Option<String> {
    frontmatter(content)?.get("name")?.as_str().map(str::trim).filter(|n| !n.is_empty()).map(str::to_string)
}

/// The `skills` field of a subagent file's frontmatter, written as a list or as one comma-separated string.
pub fn preloaded_skills(content: &str) -> Vec<String> {
    let Some(yaml) = frontmatter(content) else { return Vec::new() };
    let names: Vec<&str> = match yaml.get("skills") {
        Some(serde_yaml::Value::Sequence(items)) => items.iter().filter_map(|i| i.as_str()).collect(),
        Some(serde_yaml::Value::String(line)) => line.split(',').collect(),
        _ => Vec::new(),
    };
    names.into_iter().map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).collect()
}
