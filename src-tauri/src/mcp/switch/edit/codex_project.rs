//! Codex's per-repository switch: a `[mcp_servers.<name>] enabled = false`
//! stub in `<repo>/.codex/config.toml`. Pure text in, text out.

use toml_edit::{DocumentMut, Item, Table};

use super::{
    close_up_last_value, parse_toml, toml_text, EditError, FLAG_IS_NOT_A_BOOLEAN, WOULD_NOT_COME_BACK,
};

/// The `enabled` of `[mcp_servers.<name>]`; `None` where the file says nothing.
pub fn override_of(body: Option<&str>, name: &str) -> Result<Option<bool>, EditError> {
    let doc = parse_toml(body.unwrap_or(""))?;
    let Some(entry) = doc.get("mcp_servers").and_then(Item::as_table_like).and_then(|s| s.get(name)) else {
        return Ok(None);
    };
    match entry.as_table_like().and_then(|t| t.get("enabled")) {
        None => Ok(None),
        Some(flag) => flag
            .as_bool()
            .map(Some)
            .ok_or_else(|| EditError::Unparseable(FLAG_IS_NOT_A_BOOLEAN.to_string())),
    }
}

/// `off` writes `enabled = false` into the server's table, adding a stub
/// table when there is none. On removes the table when `enabled` is its only
/// key, and the key alone otherwise, so off-then-on gives the bytes back.
pub fn set_override(body: Option<&str>, name: &str, off: bool) -> Result<String, EditError> {
    // A missing file is "" for the edit and "\n" for the line-ending fixups,
    // which would otherwise strip the one newline a created file needs.
    let (text, shape) = (body.unwrap_or(""), body.unwrap_or("\n"));
    let mut doc = parse_toml(text)?;
    if !text.is_empty() && toml_text(&doc, text) != text {
        return Err(EditError::Unparseable(WOULD_NOT_COME_BACK.to_string()));
    }
    // An inline `mcp_servers = {..}` is a shape the stub cannot join; refuse it whole.
    if matches!(doc.get("mcp_servers"), Some(Item::Value(toml_edit::Value::InlineTable(_)))) {
        return Err(EditError::UnsupportedDialect);
    }
    let current = override_of(Some(text), name)?;
    if (off && current == Some(false)) || (!off && current.is_none()) {
        return Ok(text.to_string());
    }
    if off && current.is_none() && !declared(&doc, name) {
        return append_stub(text, name);
    }
    if !off {
        if let Some(out) = without_stub_table(text, name) {
            return Ok(out);
        }
    }
    if off {
        switch_off(&mut doc, name)?;
    } else {
        switch_on(&mut doc, name);
    }
    Ok(toml_text(&doc, shape))
}

fn declared(doc: &DocumentMut, name: &str) -> bool {
    doc.get("mcp_servers").and_then(Item::as_table_like).is_some_and(|s| s.contains_key(name))
}

/// A new `[mcp_servers.<name>]` table after everything already in the file.
/// toml_edit would slot it above the file's trailing comments, which is not
/// where an override belongs. The library writes the key, so quoting is its.
fn append_stub(text: &str, name: &str) -> Result<String, EditError> {
    let mut stub = DocumentMut::new();
    let mut parent = Table::new();
    parent.set_implicit(true);
    let mut entry = Table::new();
    entry.insert("enabled", toml_edit::value(false));
    parent.insert(name, Item::Table(entry));
    stub.insert("mcp_servers", Item::Table(parent));
    let gap = match text {
        "" => "",
        t if t.ends_with('\n') => "\n",
        // No blank line: `without_stub_table` reads a table that follows a bare line as the one that added the newline.
        _ => "\n",
    };
    let out = format!("{text}{gap}{stub}");
    // An inline `mcp_servers = {..}` cannot take a header table after it.
    parse_toml(&out).map_err(|_| EditError::UnsupportedDialect)?;
    Ok(out)
}

/// The text with a `[mcp_servers.<name>]` table cut out, when `enabled` is its
/// only key. Cut as text: toml_edit hangs the comments above a table on the
/// table, so removing it through the tree would take them along.
fn without_stub_table(text: &str, name: &str) -> Option<String> {
    let doc = toml_edit::Document::parse(text).ok()?;
    let table = doc.get("mcp_servers")?.as_table_like()?.get(name)?.as_table()?;
    let flag = table.get("enabled")?;
    if table.len() != 1 {
        return None;
    }
    let (start, value_end) = (table.span()?.start, flag.span()?.end);
    let end = text[value_end..].find('\n').map_or(text.len(), |i| value_end + i + 1);
    let head = &text[..start];
    // Take back the blank line `append_stub` put above the table.
    let head = match head.strip_suffix("\n\n") {
        Some(h) => &text[..h.len() + 1],
        // At the end of the file with no blank line above: the newline was ours too.
        None if end == text.len() && head.len() > 1 => head.strip_suffix('\n').unwrap_or(head),
        None => head,
    };
    let out = format!("{head}{}", &text[end..]);
    parse_toml(&out).ok().map(|_| out)
}

fn switch_off(doc: &mut DocumentMut, name: &str) -> Result<(), EditError> {
    let servers = doc.entry("mcp_servers").or_insert_with(|| {
        let mut parent = Table::new();
        parent.set_implicit(true);
        Item::Table(parent)
    });
    let servers = servers.as_table_like_mut().ok_or(EditError::UnsupportedDialect)?;
    let entry = servers.entry(name).or_insert_with(|| Item::Table(Table::new()));
    if let Some(inline) = entry.as_inline_table_mut() {
        close_up_last_value(inline);
    }
    let entry = entry.as_table_like_mut().ok_or(EditError::UnsupportedDialect)?;
    match entry.get_mut("enabled") {
        Some(Item::Value(held)) => {
            let mut next = toml_edit::Value::from(false);
            *next.decor_mut() = held.decor().clone();
            *held = next;
        }
        _ => {
            entry.insert("enabled", toml_edit::value(false));
        }
    }
    Ok(())
}

fn switch_on(doc: &mut DocumentMut, name: &str) {
    let Some(servers) = doc.get_mut("mcp_servers").and_then(Item::as_table_like_mut) else { return };
    let only_flag = servers
        .get(name)
        .and_then(Item::as_table_like)
        .is_some_and(|t| t.len() == 1 && t.contains_key("enabled"));
    if only_flag {
        servers.remove(name);
    } else if let Some(entry) = servers.get_mut(name).and_then(Item::as_table_like_mut) {
        entry.remove("enabled");
    }
    // The parent Hanger made is implicit; one the user wrote stays.
    let emptied = servers.is_empty() && doc.get("mcp_servers").and_then(Item::as_table).is_some_and(Table::is_implicit);
    if emptied {
        doc.remove("mcp_servers");
    }
}
