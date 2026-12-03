use std::path::Path;
use tauri_app_lib::usage::names::*;

fn srv(name: &str) -> KnownServer {
    KnownServer { name: name.into(), connector: false, plugin: false }
}
fn connector(name: &str) -> KnownServer {
    KnownServer { connector: true, ..srv(name) }
}
fn plugin(name: &str) -> KnownServer {
    KnownServer { plugin: true, ..srv(name) }
}

#[test] fn a_skill_answers_to_its_name_its_folder_a_link_name_and_a_qualified_form() {
    let a = skill_aliases("probe-name", Path::new("/s/probe-folder"), &["probe-link".into()]);
    for call in ["probe-name", "probe-folder", "probe-link", "probe-plugin:probe-name", "apps/web:probe-folder"] {
        assert!(skill_match(call, &a), "{call}");
    }
    assert!(!skill_match("probe-name-2", &a));
    assert!(!skill_match("s", &a));
}
#[test] fn claude_server_names_are_normalised() {
    let k = [srv("docs"), srv("my.docs server"), connector("Docs"), plugin("probe")];
    assert_eq!(namespace("my.docs server"), "my_docs_server");
    assert_eq!(claude_mcp_servers("my_docs_server", "look", &k), vec![1]);
    assert_eq!(claude_mcp_servers("claude_ai_Docs", "read", &k), vec![2]);
    assert_eq!(claude_mcp_servers("plugin_probe-plugin_probe", "x", &k), vec![3]);
    assert_eq!(claude_mcp_servers("unknown", "x", &k), Vec::<usize>::new());
}
#[test] fn every_server_a_call_could_belong_to_matches() {
    // "my  server" -> "my__server"; the recorder split its call as ("my", "server__look")
    assert_eq!(claude_mcp_servers("my", "server__look", &[srv("my"), srv("my  server")]), vec![0, 1]);
}
#[test] fn a_connector_also_answers_to_its_name_with_underscore_runs_collapsed() {
    // Claude Code collapses and trims the underscores of a "claude.ai " name; the prefix is not stored.
    assert_eq!(claude_mcp_servers("claude_ai_Foo_beta", "read", &[connector("Foo (beta)")]), vec![0]);
    assert_eq!(claude_mcp_servers("claude_ai_Foo_beta", "read", &[srv("Foo (beta)")]), Vec::<usize>::new());
}
#[test] fn a_plugin_server_holding_a_double_underscore_matches() {
    // "plugin_probe-plugin_my__server", split by the recorder at the first "__"
    assert_eq!(claude_mcp_servers("plugin_probe-plugin_my", "server__look", &[plugin("my  server")]), vec![0]);
    assert_eq!(claude_mcp_servers("plugin_probe-plugin_my", "server__look", &[srv("my  server")]), Vec::<usize>::new());
}
#[test] fn a_plugin_whose_own_name_holds_a_double_underscore_matches() {
    // plugin "my__plugin", server "probe"
    assert_eq!(claude_mcp_servers("plugin_my", "plugin_probe__x", &[plugin("probe")]), vec![0]);
    assert_eq!(claude_mcp_servers("plugin_my", "plugin_probe__x", &[srv("probe")]), Vec::<usize>::new());
}
#[test] fn codex_matches_raw_or_normalised() {
    assert_eq!(codex_mcp_servers("my.docs", &[srv("my.docs")]), vec![0]);
    assert_eq!(codex_mcp_servers("my_docs", &[srv("my.docs")]), vec![0]);
}
#[test] fn a_subagents_preloaded_skills_are_read_in_either_shape() {
    assert_eq!(preloaded_skills("---\nname: a\ndescription: d\nskills:\n  - one\n  - two\n---\n"), ["one", "two"]);
    assert_eq!(preloaded_skills("---\nname: a\ndescription: d\nskills: one, two\n---\n"), ["one", "two"]);
    assert!(preloaded_skills("no frontmatter").is_empty());
}
