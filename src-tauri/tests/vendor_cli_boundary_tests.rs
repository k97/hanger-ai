//! Q10: the MCP server never reaches a vendor CLI write. It reads every `.rs`
//! under `src/mcp_server/` as text and fails on the module names and on the
//! command and function names that would reach one through a `lib.rs` wrapper
//! or a re-export.

use std::fs;
use std::path::{Path, PathBuf};

const FORBIDDEN: &[&str] = &[
    "vendor_cli",
    "gh_skill",
    "claude_plugin",
    "install_gh_skill",
    "update_gh_skill",
    "change_claude_plugin",
    "add_plugin_marketplace",
    "remove_plugin_marketplace",
    "change_plugin",
    "add_marketplace",
    "remove_marketplace",
];

fn server_files() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/mcp_server");
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .collect();
    files.sort();
    files
}

#[test]
fn no_mcp_server_file_reaches_vendor_cli() {
    let files = server_files();
    assert!(!files.is_empty(), "read no files under src/mcp_server");
    let mut found = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap_or_else(|e| panic!("cannot read {}: {e}", file.display()));
        for word in FORBIDDEN.iter().filter(|w| text.contains(**w)) {
            found.push(format!("{} mentions `{word}`", file.display()));
        }
    }
    assert!(found.is_empty(), "the MCP server reaches a vendor CLI write:\n{}", found.join("\n"));
}

#[test]
fn the_guard_reads_real_files() {
    let names: Vec<String> = server_files()
        .iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    assert!(names.iter().any(|n| n == "tools.rs"), "tools.rs is not among {names:?}");
}

// ---- the Agent module (round 61 answer 5, plan 2026-12-01 S1.1) ----
//
// The Agent runs in the app process and will own host tools that search and install. It reaches
// a vendor CLI through one seam, `skill_source`, which `lib.rs` hands in; it never names the
// CLI code itself. So the same word list holds here as for the MCP server, with no allowance
// for `gh_skill::search` or `::status`: a function nothing under `src/agent/` calls needs no
// exception. Three words more (dev review, finding 5): `Command::new` and `run_capture`, the ways to start a
// program, and `mcp::switch::vendor`, the module that writes through `claude`.
//
// This guards NAMES, not the property that the Agent starts no vendor program. A re-export outside this folder
// (`pub use crate::vendor_cli::gh_skill as gh;` in `skill_source`), `include!` or `#[path]` into another folder
// would get past it, and an allowance is by file name and word. It is a tripwire for the obvious route. The S2b --dev review
// replayed exactly that (G2: a `pub use ... gh_skill as ghx;` in `skill_source/mod.rs`, imported by `agent/host_tools.rs`, left it green)
// and it is accepted here in writing: the guard matches names, not the property that the Agent reaches no install or write path.

/// Every `.rs` under `dir`, at any depth: `agent/wire/` is a subfolder.
fn rs_under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in fs::read_dir(&d).unwrap_or_else(|e| panic!("cannot read {}: {e}", d.display())).flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

/// Plus, from the S2b --dev review (G1, G2): the names S2.4's installer and record writer will have, and the staged-file reader the
/// Agent has no business with, so S2.4 starts armed. None is in `src/agent/` today.
///
/// S2c --dev review, finding 3: and the names the installer's Undo, its recovery and the approval have (`approve::` is the whole
/// module: the Agent files proposals and never decides them). The header above stands: these are NAMES, a tripwire.
///
/// S2d: and the Redo surface, `redo_install` and the `redo_vendor_change` command (`vendor_cli::redo` is caught as `vendor_cli`).
///
/// S2b: and the person's Update, `skill_source::update`, the `propose_skill_update` command and the `propose_update` filer; and, from the
/// S2b `--dev` review (finding 1), `skill_source::swap`, the module that overwrites the store folder, with its entry points by name.
const AGENT_EXTRA: &[&str] = &[
    "Command::new",
    "run_capture",
    "mcp::switch::vendor",
    "skill_source::install",
    "records::write",
    "view::read_text",
    "skill_source::undo",
    "skill_source::recover",
    "undo_install",
    "redo_install",
    "redo_vendor_change",
    "skill_source::update",
    "skill_source::swap",
    "swap::",
    "update_with",
    "undo_update",
    "propose_skill_update",
    "propose_update",
    "approve::decide",
    "approve::",
];

/// The `skill_source` modules the Agent never imports. A brace import (`use crate::skill_source::{pin, install}`) names none of the
/// strings above, so it is read here, one item at a time: the first path segment of each item, aliased or not, over any number of lines.
const INSTALLER_MODULES: &[&str] = &["install", "undo", "recover", "update", "swap"];

fn brace_imports(text: &str) -> Vec<String> {
    let braces = regex::Regex::new(r"skill_source::\{([^}]*)\}").unwrap();
    braces
        .captures_iter(text)
        .flat_map(|c| c[1].split(',').map(|item| item.trim().split(|ch: char| ch == ':' || ch.is_whitespace()).next().unwrap_or("").to_string()).collect::<Vec<_>>())
        .filter(|item| INSTALLER_MODULES.contains(&item.as_str()))
        .collect()
}

/// The only two uses under `src/agent/`: the one spawn of Hanger's own MCP child, and the login shell that is asked
/// whether a provider key exists. Neither starts a vendor program.
const AGENT_ALLOWED: &[(&str, &str)] = &[("mcp_client.rs", "Command::new"), ("key.rs", "run_capture")];

/// One line per forbidden word a file under `dir` mentions, less the two allowances.
fn mentions(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for file in rs_under(dir) {
        let text = fs::read_to_string(&file).unwrap_or_else(|e| panic!("cannot read {}: {e}", file.display()));
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let words = FORBIDDEN.iter().chain(AGENT_EXTRA.iter()).filter(|w| !AGENT_ALLOWED.contains(&(name, **w)));
        found.extend(words.filter(|w| text.contains(**w)).map(|w| format!("{} mentions `{w}`", file.display())));
        found.extend(brace_imports(&text).into_iter().map(|m| format!("{} brace-imports `{m}` from skill_source", file.display())));
    }
    found
}

fn agent_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/agent")
}

#[test]
fn no_agent_file_names_a_vendor_cli() {
    let found = mentions(&agent_dir());
    assert!(found.is_empty(), "the Agent reaches a vendor CLI directly; go through `skill_source`:\n{}", found.join("\n"));
}

#[test]
fn the_agent_guard_reads_real_files_at_depth() {
    let names: Vec<String> = rs_under(&agent_dir()).iter().filter_map(|p| p.strip_prefix(agent_dir()).ok().map(|r| r.to_string_lossy().into_owned())).collect();
    assert!(names.iter().any(|n| n == "runner.rs"), "runner.rs is not among {names:?}");
    assert!(names.iter().any(|n| n.starts_with("wire/")), "no file under agent/wire/ among {names:?}");
}

/// A detector that cannot fail is decoration (`verification.md`): copy `src/agent/` aside, plant a
/// line naming the install in a copy of `runner.rs`, and the scan must name that file.
#[test]
fn a_planted_install_call_in_a_copy_of_the_agent_fails_the_scan() {
    let tmp = tempfile::tempdir().unwrap();
    for file in rs_under(&agent_dir()) {
        let to = tmp.path().join(file.strip_prefix(agent_dir()).unwrap());
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(&file, &to).unwrap();
    }
    assert!(mentions(tmp.path()).is_empty(), "the copy should start clean");
    let runner = tmp.path().join("runner.rs");
    let mut text = fs::read_to_string(&runner).unwrap();
    text.push_str("\nfn planted() { let _ = crate::vendor_cli::gh_skill::install; }\n");
    fs::write(&runner, text).unwrap();
    let found = mentions(tmp.path());
    assert!(found.iter().any(|f| f.contains("runner.rs") && f.contains("gh_skill")), "{found:?}");
}

/// The three routes the dev review replayed past a name match on the vendor words: a spawn, the shared spawn
/// helper, and the module that writes through `claude`. Each planted in a copy of a file that has no allowance.
#[test]
fn a_planted_spawn_or_helper_or_vendor_module_in_a_copy_of_the_agent_fails_the_scan() {
    for (file, line, word) in [
        ("run.rs", "fn planted() { let _ = std::process::Command::new(\"/opt/homebrew/bin/gh\"); }", "Command::new"),
        ("answer.rs", "fn planted() { let _ = crate::engine_status::run::run_capture_scrubbed; }", "run_capture"),
        ("event.rs", "fn planted() { let _ = crate::mcp::switch::vendor::claude_add; }", "mcp::switch::vendor"),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        for f in rs_under(&agent_dir()) {
            let to = tmp.path().join(f.strip_prefix(agent_dir()).unwrap());
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::copy(&f, &to).unwrap();
        }
        assert!(mentions(tmp.path()).is_empty(), "the copy should start clean");
        let path = tmp.path().join(file);
        let mut text = fs::read_to_string(&path).unwrap();
        text.push_str(&format!("\n{line}\n"));
        fs::write(&path, text).unwrap();
        let found = mentions(tmp.path());
        assert!(found.iter().any(|f| f.contains(file) && f.contains(word)), "{word} in {file}: {found:?}");
    }
}

/// An allowance is by file name and word, so a file of that name elsewhere would be let through: the guard reads names,
/// not the property that the Agent starts no vendor program.
#[test]
fn the_two_allowances_are_the_only_ones_and_each_names_a_file_that_exists() {
    for (file, word) in AGENT_ALLOWED {
        let found: Vec<_> = rs_under(&agent_dir()).into_iter().filter(|p| p.file_name().is_some_and(|n| n == *file)).collect();
        assert_eq!(found.len(), 1, "{file}");
        assert!(fs::read_to_string(&found[0]).unwrap().contains(word), "{file} no longer holds {word}: drop the allowance");
    }
    assert_eq!(AGENT_ALLOWED.len(), 2);
}

/// S2b --dev review, G1 and G2: the names S2.4's installer and record writer will have are in the list before they exist, so S2.4
/// starts armed. Planted in copies of files that name none of them today, and each must be found. Like the guard itself this reads
/// NAMES: an alias or a brace import (`use skill_source::{install as i}`) is a tripwire's blind spot, accepted in writing above.
#[test]
fn a_planted_installer_or_record_writer_name_in_a_copy_of_the_agent_fails_the_scan() {
    for (file, line, word) in [
        ("run.rs", "fn planted() { let _ = crate::skill_source::install::write; }", "skill_source::install"),
        ("answer.rs", "fn planted() { let _ = crate::skill_source::records::write; }", "records::write"),
        ("event.rs", "fn planted() { let _ = crate::skill_source::view::read_text; }", "view::read_text"),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        for f in rs_under(&agent_dir()) {
            let to = tmp.path().join(f.strip_prefix(agent_dir()).unwrap());
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::copy(&f, &to).unwrap();
        }
        assert!(mentions(tmp.path()).is_empty(), "the copy should start clean");
        let path = tmp.path().join(file);
        let mut text = fs::read_to_string(&path).unwrap();
        text.push_str(&format!("\n{line}\n"));
        fs::write(&path, text).unwrap();
        let found = mentions(tmp.path());
        assert!(found.iter().any(|f| f.contains(file) && f.contains(word)), "{word} in {file}: {found:?}");
    }
}

/// S2c --dev review, finding 3: the names the installer's Undo, its recovery and the approval have, in the list as the S2b review
/// asked. `approve::` is the whole module: the Agent files proposals and never decides them, so it has no use for any of it.
#[test]
fn a_planted_undo_recovery_or_approval_name_in_a_copy_of_the_agent_fails_the_scan() {
    for (file, line, word) in [
        ("run.rs", "fn planted() { let _ = crate::skill_source::undo::redo_install; }", "skill_source::undo"),
        ("answer.rs", "fn planted() { let _ = crate::skill_source::recover::at_start; }", "skill_source::recover"),
        ("event.rs", "fn planted() { let _ = undo_install; }", "undo_install"),
        ("run.rs", "fn planted() { let _ = crate::mcp_server::approve::decide; }", "approve::decide"),
        ("answer.rs", "fn planted() { let _ = crate::mcp_server::approve::pending; }", "approve::"),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        for f in rs_under(&agent_dir()) {
            let to = tmp.path().join(f.strip_prefix(agent_dir()).unwrap());
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::copy(&f, &to).unwrap();
        }
        assert!(mentions(tmp.path()).is_empty(), "the copy should start clean");
        let path = tmp.path().join(file);
        let mut text = fs::read_to_string(&path).unwrap();
        text.push_str(&format!("\n{line}\n"));
        fs::write(&path, text).unwrap();
        let found = mentions(tmp.path());
        assert!(found.iter().any(|f| f.contains(file) && f.contains(word)), "{word} in {file}: {found:?}");
    }
}

/// S2d: the Redo surface adds `vendor_cli::redo`, `redo_install` and the `redo_vendor_change` command. The Agent files proposals and
/// never puts a skill back, so none may be named under `src/agent/`. A name tripwire, like the rest.
#[test]
fn a_planted_redo_name_in_a_copy_of_the_agent_fails_the_scan() {
    for (file, line, word) in [
        ("run.rs", "fn planted() { let _ = crate::vendor_cli::redo; }", "vendor_cli"),
        ("answer.rs", "fn planted() { let _ = redo_install; }", "redo_install"),
        ("event.rs", "fn planted() { let _ = \"redo_vendor_change\"; }", "redo_vendor_change"),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        for f in rs_under(&agent_dir()) {
            let to = tmp.path().join(f.strip_prefix(agent_dir()).unwrap());
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::copy(&f, &to).unwrap();
        }
        assert!(mentions(tmp.path()).is_empty(), "the copy should start clean");
        let path = tmp.path().join(file);
        let mut text = fs::read_to_string(&path).unwrap();
        text.push_str(&format!("\n{line}\n"));
        fs::write(&path, text).unwrap();
        let found = mentions(tmp.path());
        assert!(found.iter().any(|f| f.contains(file) && f.contains(word)), "{word} in {file}: {found:?}");
    }
}

/// The review's plant G3: a brace import names none of the strings above (`skill_source::{install}` is not `skill_source::install`),
/// and the installer's functions are then reached as `install::install(..)`. A brace-aware read of the one import form that matters
/// catches it; an alias of the whole module (`use crate::skill_source as s;`) still gets past, which is accepted in writing here.
#[test]
fn a_brace_import_of_the_installer_modules_in_a_copy_of_the_agent_fails_the_scan() {
    for (file, line, module) in [
        ("run.rs", "use crate::skill_source::{pin, install};", "install"),
        ("answer.rs", "use crate::skill_source::{undo as u, RawHit};", "undo"),
        ("event.rs", "use crate::skill_source::{\n    fetch,\n    recover,\n};", "recover"),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        for f in rs_under(&agent_dir()) {
            let to = tmp.path().join(f.strip_prefix(agent_dir()).unwrap());
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::copy(&f, &to).unwrap();
        }
        let path = tmp.path().join(file);
        let mut text = fs::read_to_string(&path).unwrap();
        text.push_str(&format!("\n{line}\n"));
        fs::write(&path, text).unwrap();
        let found = mentions(tmp.path());
        assert!(found.iter().any(|f| f.contains(file) && f.contains("brace") && f.contains(module)), "{module} in {file}: {found:?}");
    }
    // What the Agent does import (host_tools.rs: `skill_source::{pin, RawHit, ...}`) is not flagged.
    assert!(mentions(&agent_dir()).is_empty());
}

/// S2b `--dev` review, finding 1: `skill_source::swap` is the function that overwrites the store folder, and it was in no list, so a
/// plain `use crate::skill_source::swap;` planted under `src/agent/` compiled and every guard stayed green; nor did the brace list
/// know `update` or `swap`. Each form planted in a copy of a file that names none of them today, and each must be found. Still NAMES: an
/// alias of the whole module (`use crate::skill_source as s;`) gets past `skill_source::`-prefixed words, so the module's own entry points
/// (`swap::`, `update_with`, `undo_update`) are in the list too. The header above stands: a tripwire on names.
#[test]
fn a_planted_swap_or_update_module_in_a_copy_of_the_agent_fails_the_scan() {
    for (file, line, word) in [
        ("answer.rs", "use crate::skill_source::swap;", "skill_source::swap"),
        ("run.rs", "fn planted() { let _ = crate::skill_source::swap::update; }", "skill_source::swap"),
        ("event.rs", "fn planted() { let _ = s::swap::update; }", "swap::"),
        ("run.rs", "fn planted() { let _ = update_with; }", "update_with"),
        ("event.rs", "fn planted() { let _ = undo_update; }", "undo_update"),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        for f in rs_under(&agent_dir()) {
            let to = tmp.path().join(f.strip_prefix(agent_dir()).unwrap());
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::copy(&f, &to).unwrap();
        }
        assert!(mentions(tmp.path()).is_empty(), "the copy should start clean");
        let path = tmp.path().join(file);
        let mut text = fs::read_to_string(&path).unwrap();
        text.push_str(&format!("\n{line}\n"));
        fs::write(&path, text).unwrap();
        let found = mentions(tmp.path());
        assert!(found.iter().any(|f| f.contains(file) && f.contains(word)), "{word} in {file}: {found:?}");
    }
}

/// The review's second plant, and its swap twin: a brace import names none of the strings above, so `update` and `swap` are read as
/// the installer's modules too (`update` is the person's Update, `swap` the store overwrite).
#[test]
fn a_brace_import_of_update_or_swap_in_a_copy_of_the_agent_fails_the_scan() {
    for (file, line, module) in [
        ("answer.rs", "use crate::skill_source::{update as u_alias};", "update"),
        ("run.rs", "use crate::skill_source::{pin, swap};", "swap"),
        ("event.rs", "use crate::skill_source::{\n    fetch,\n    swap as w,\n};", "swap"),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        for f in rs_under(&agent_dir()) {
            let to = tmp.path().join(f.strip_prefix(agent_dir()).unwrap());
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::copy(&f, &to).unwrap();
        }
        let path = tmp.path().join(file);
        let mut text = fs::read_to_string(&path).unwrap();
        text.push_str(&format!("\n{line}\n"));
        fs::write(&path, text).unwrap();
        let found = mentions(tmp.path());
        assert!(found.iter().any(|f| f.contains(file) && f.contains("brace") && f.contains(module)), "{module} in {file}: {found:?}");
    }
    assert!(mentions(&agent_dir()).is_empty(), "what the Agent imports today is not flagged");
}

// ---- the Find on GitHub commands (round 61 answer 4, plan 2026-12-01 S3.1) ----
//
// The Skills list no longer searches, previews or installs through `gh`: the Agent does the finding and the
// approval band does the installing. `get_gh_skills` and `update_gh_skill` stay, for skills already installed
// from GitHub. This reads `lib.rs` as text, so it is a tripwire on the three names, not on what a renamed
// command would do.

const REMOVED_GH_COMMANDS: &[&str] = &["search_gh_skills", "preview_gh_skill", "install_gh_skill"];

fn lib_rs() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs");
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

fn removed_commands_named(text: &str) -> Vec<&'static str> {
    REMOVED_GH_COMMANDS.iter().copied().filter(|name| text.contains(name)).collect()
}

#[test]
fn no_command_in_lib_rs_names_search_preview_or_install_gh_skill() {
    let found = removed_commands_named(&lib_rs());
    assert!(found.is_empty(), "lib.rs still names the removed Find on GitHub commands: {found:?}");
}

#[test]
fn the_removed_command_guard_reads_lib_rs_and_fails_on_a_planted_name() {
    // It read the real file: the two commands that stay are in it.
    let text = lib_rs();
    assert!(text.contains("async fn get_gh_skills") && text.contains("async fn update_gh_skill"), "lib.rs lost an Update command or the guard reads the wrong file");
    // And it fires on each name, as a definition and as a `generate_handler!` member, whatever else the file holds.
    for name in REMOVED_GH_COMMANDS {
        for planted in [format!("async fn get_gh_skills() {{}}\nasync fn {name}() {{}}\n"), format!("            get_gh_skills,\n            {name},\n")] {
            assert_eq!(removed_commands_named(&planted), vec![*name], "{name}");
        }
    }
    assert!(removed_commands_named("get_gh_skills, update_gh_skill").is_empty());
}
