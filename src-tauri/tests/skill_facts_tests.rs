//! `skill_facts` (plan 4.3 step 6, S2a review finding 5): the `github-*` keys a `SKILL.md`'s leading block carries, which the
//! card flags. The flag is a line match, not a YAML parse: a hostile block could expand an alias into a very large value, and
//! nothing the person is protected by depends on the flag (the gh Update exclusion is keyed on Hanger's own record). The
//! match reads a key where YAML reads one on that line: at the start of a line (after indentation, a list dash or a quote)
//! and in a one-line flow map after `{` or `,`.

use tauri_app_lib::skill_source::flags::skill_facts;

fn keys(block: &str) -> Vec<String> {
    skill_facts(format!("---\n{block}\n---\nbody\n").as_bytes()).preset_gh_keys
}

#[test]
fn a_plain_a_quoted_and_a_dashed_key_are_recorded() {
    assert_eq!(keys("metadata:\n  github-repo: a/b\n  \"github-path\": x\n  'github-ref': main\n  - github-pinned: true"), ["github-repo", "github-path", "github-ref", "github-pinned"]);
}

#[test]
fn a_key_in_a_one_line_flow_map_is_recorded() {
    assert_eq!(keys("metadata: {github-tree-sha: abc, \"github-repo\": a/b}"), ["github-tree-sha", "github-repo"]);
    assert_eq!(keys("meta: { github-ref : x }"), ["github-ref"]);
}

#[test]
fn prose_and_values_and_the_body_are_not_keys() {
    assert!(keys("description: see github-repo: here for more\nname: github-helper\nnote: github-ref").is_empty());
    let facts = skill_facts(b"---\nname: x\n---\nmetadata:\n  github-repo: a/b\n");
    assert!(facts.preset_gh_keys.is_empty(), "a line after the closing --- is the body: {facts:?}");
    assert!(skill_facts(b"github-repo: a/b\nno frontmatter\n").preset_gh_keys.is_empty());
}

#[test]
fn at_most_twenty_are_recorded_and_each_is_cut_to_a_name() {
    let many: String = (0..30).map(|n| format!("github-k{n}: x\n")).collect();
    assert_eq!(keys(&many).len(), 20);
    let long = format!("{}: x", format!("github-{}", "a".repeat(100)));
    assert_eq!(keys(&long)[0].len(), 40);
}
