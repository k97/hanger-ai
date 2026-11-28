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
