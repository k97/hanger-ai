//! Gemini CLI's per-repository switch: the server's name in `mcp.excluded` of
//! `<repo>/.gemini/settings.json`. Pure text in, text out.

use jsonc_parser::cst::{CstArray, CstInputValue, CstNode, CstObject, CstObjectProp};

use super::{last_prop, parse_json, props_named, state_object, EditError, JSONC};

const NOT_SHAPED_FOR_EXCLUDED: &str = "the settings file's mcp or mcp.excluded is not an object or a list";

/// The `mcp.excluded` list of a settings file, if it has one.
fn excluded_list(root: &CstObject) -> Result<Option<(CstObject, CstArray)>, EditError> {
    let bad = || EditError::Unparseable(NOT_SHAPED_FOR_EXCLUDED.to_string());
    let Some(mcp) = last_prop(root, "mcp") else { return Ok(None) };
    let mcp = mcp.object_value().ok_or_else(bad)?;
    let Some(list) = last_prop(&mcp, "excluded") else { return Ok(None) };
    Ok(Some((mcp.clone(), list.array_value().ok_or_else(bad)?)))
}

fn matches(node: &CstNode, name: &str) -> bool {
    node.as_string_lit().and_then(|s| s.decoded_value().ok()).as_deref() == Some(name)
}

/// Whether `name` is in `mcp.excluded`. A missing file says no.
pub fn is_excluded(body: Option<&str>, name: &str) -> Result<bool, EditError> {
    let Some(text) = body else { return Ok(false) };
    let root = parse_json(text, &JSONC)?;
    Ok(excluded_list(&state_object(&root)?)?
        .is_some_and(|(_, list)| list.elements().iter().any(|e| matches(e, name))))
}

/// `name` added to or removed from `mcp.excluded`; the rest of the file keeps
/// its bytes. Removing the last name takes `excluded` with it, and `mcp` too
/// when that leaves it empty. A file Hanger created from nothing comes back
/// as `""`: it is told by being the exact text creation produces.
pub fn set_excluded(body: Option<&str>, name: &str, excluded: bool) -> Result<String, EditError> {
    let text = body.unwrap_or("{}");
    let out = edit(text, name, excluded)?;
    let gone = !excluded && parse_json(&out, &JSONC).ok().and_then(|r| r.object_value()).is_some_and(|o| o.properties().is_empty());
    if gone && edit("{}", name, true).as_deref() == Ok(text) {
        return Ok(String::new());
    }
    Ok(out)
}

fn edit(text: &str, name: &str, excluded: bool) -> Result<String, EditError> {
    let root = parse_json(text, &JSONC)?;
    let file = state_object(&root)?;
    let held = excluded_list(&file)?;
    let present = held.as_ref().is_some_and(|(_, list)| list.elements().iter().any(|e| matches(e, name)));
    if present == excluded {
        return Ok(text.to_string());
    }
    let one = || CstInputValue::Array(vec![CstInputValue::String(name.to_string())]);
    match (held, excluded) {
        (Some((_, list)), true) => {
            let was_one_line = !list.children().iter().any(CstNode::is_newline);
            let pad = pad_after_open(&list.children());
            list.append(CstInputValue::String(name.to_string()));
            if was_one_line {
                collapse(&list.children(), &pad);
            }
        }
        (None, true) => match last_prop(&file, "mcp") {
            Some(mcp) => {
                let mcp = mcp.object_value().ok_or(EditError::Unparseable(NOT_SHAPED_FOR_EXCLUDED.to_string()))?;
                put(&mcp, "excluded", one());
            }
            None => {
                put(&file, "mcp", CstInputValue::Object(vec![("excluded".to_string(), one())]));
            }
        },
        (Some((mcp, list)), false) => {
            list.elements().into_iter().filter(|e| matches(e, name)).for_each(|e| e.remove());
            if list.elements().is_empty() {
                props_named(&mcp, "excluded").into_iter().for_each(CstObjectProp::remove);
                if mcp.properties().is_empty() {
                    props_named(&file, "mcp").into_iter().for_each(CstObjectProp::remove);
                }
            }
        }
        (None, false) => unreachable!("not present and asked to remove returns above"),
    }
    Ok(root.to_string())
}

/// What follows the open bracket of a one-line container: a space in
/// `{ "a": 1 }`, nothing in `{"a":1}`.
fn pad_after_open(children: &[CstNode]) -> String {
    children.get(1).and_then(|c| c.as_whitespace()).map(|w| w.value()).unwrap_or_default()
}

/// Take back the line breaks jsonc-parser adds on an insert, so a container
/// written on one line stays on one line and a removal gives the bytes back.
fn collapse(children: &[CstNode], pad: &str) {
    let mut after_newline = false;
    for child in children {
        if child.is_newline() {
            child.clone().remove();
            after_newline = true;
            continue;
        }
        if after_newline {
            if let Some(indent) = child.as_whitespace() {
                if pad.is_empty() {
                    child.clone().remove();
                } else {
                    indent.set_value(pad.to_string());
                }
            }
        }
        after_newline = false;
    }
}

/// `edit.rs::json_insert` for a value that is not a boolean: a key goes first
/// in the object, and an object on one line stays on one line, new value
/// included.
fn put(object: &CstObject, key: &str, value: CstInputValue) {
    let before = object.children();
    if before.iter().any(CstNode::is_newline) {
        let comment_beside_brace =
            before.iter().skip(1).take_while(|c| !c.is_newline()).any(CstNode::is_comment);
        if comment_beside_brace {
            object.append(key, value);
        } else {
            object.insert(0, key, value);
        }
        return;
    }
    let pad = pad_after_open(&before);
    let prop = object.insert(0, key, value);
    collapse(&prop.children(), "");
    collapse(&object.children(), &pad);
}
