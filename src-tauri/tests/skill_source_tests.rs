//! The skill-search seam and its GitHub adapter (plan 2026-12-01 S1.2) against a `#!/bin/sh` fake
//! `gh` that prints a recorded `gh skill search` reply and logs its argv. No test runs a real `gh`.
//!
//! The fixtures in `tests/fixtures/skill_sources/` were recorded on 2026-12-01 with
//! `gh skill search <query> --json skillName,repo,path,description,stars --limit 8` (queries `pdf` and
//! `git`), every description cut to 90 characters, nothing else kept.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use tauri_app_lib::skill_source::sources::{Github, GITHUB_LIMIT};
use tauri_app_lib::skill_source::{SearchSource, SourceFailure};
use tauri_app_lib::vendor_cli::gh_skill::{search, search_limited};
use tauri_app_lib::vendor_cli::Cli;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/skill_sources").join(name)
}

/// A fake `gh` in `dir`: `skill --help` exits `help_exit`, `auth status` exits `auth_exit`, `skill search`
/// prints `reply` (a file) or exits 1 when `reply` is `None`. Every call's argv is appended to `args.log`.
fn fake(dir: &Path, help_exit: i32, auth_exit: i32, reply: Option<&Path>) -> Cli {
    let search = reply.map_or("exit 1".to_string(), |r| format!("cat \"{}\"", r.display()));
    let body = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"{log}\"\ncase \"$1 $2\" in\n\"skill --help\") exit {help_exit};;\n\"auth status\") exit {auth_exit};;\n\"skill search\") {search};;\nesac\n",
        log = dir.join("args.log").display(),
    );
    let program = dir.join("gh");
    std::fs::write(&program, body).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    Cli { program: Some(program), path_env: "/usr/bin:/bin".into() }
}

fn logged(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("args.log")).map(|t| t.lines().map(str::to_string).collect()).unwrap_or_default()
}

#[tokio::test]
async fn gh_search_returns_path() {
    let tmp = tempfile::tempdir().unwrap();
    let gh = fake(tmp.path(), 0, 0, Some(&fixture("gh_search_git.json")));
    let got = search_limited(&gh, "git", 8).await.unwrap();
    assert_eq!(got.count, 8);
    assert_eq!(got.hits[3].name, "git-pr");
    assert_eq!(got.hits[3].path, "git/skills/git-pr/SKILL.md");
    // The path stays out of the hit's serialised form (`#[serde(skip)]`), whoever serialises it.
    assert!(!serde_json::to_string(&got.hits[3]).unwrap().contains("SKILL.md"));
}

#[tokio::test]
async fn the_github_adapter_maps_a_hit_without_losing_its_path() {
    let tmp = tempfile::tempdir().unwrap();
    let source = Github::new(fake(tmp.path(), 0, 0, Some(&fixture("gh_search_pdf.json"))));
    assert_eq!(source.name(), "github");
    let hits = source.search("pdf").await.unwrap();
    assert_eq!(hits.len(), 3);
    assert_eq!((hits[0].repo.as_str(), hits[0].name.as_str(), hits[0].path.as_str(), hits[0].stars), ("SpaceZephyr/myskill", "pdf", "pdf/SKILL.md", 341));
    assert!(hits[0].description.starts_with("Comprehensive PDF"));
}

#[tokio::test]
async fn the_adapter_asks_gh_for_eight_and_passes_the_query_as_one_argv_entry() {
    let tmp = tempfile::tempdir().unwrap();
    let source = Github::new(fake(tmp.path(), 0, 0, Some(&fixture("gh_search_pdf.json"))));
    source.search("c# tools").await.unwrap();
    let asked = logged(tmp.path()).into_iter().find(|l| l.starts_with("skill search")).expect("no search was run");
    assert_eq!(asked, "skill search --json skillName,repo,description,stars,path --limit 8 c# tools");
    assert_eq!(GITHUB_LIMIT, 8);
}

#[tokio::test]
async fn search_limited_adds_a_limit_and_search_does_not() {
    let tmp = tempfile::tempdir().unwrap();
    let gh = fake(tmp.path(), 0, 0, Some(&fixture("gh_search_pdf.json")));
    search(&gh, "pdf").await.unwrap();
    search_limited(&gh, "pdf", 3).await.unwrap();
    let searches: Vec<String> = logged(tmp.path()).into_iter().filter(|l| l.starts_with("skill search")).collect();
    assert_eq!(searches.len(), 2);
    assert!(!searches[0].contains("--limit"), "{}", searches[0]);
    assert!(searches[1].contains("--limit 3"), "{}", searches[1]);
}

#[tokio::test]
async fn a_gh_that_is_not_signed_in_is_not_signed_in_and_searches_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let source = Github::new(fake(tmp.path(), 0, 1, Some(&fixture("gh_search_pdf.json"))));
    assert_eq!(source.search("pdf").await.unwrap_err(), SourceFailure::NotSignedIn);
    assert!(!logged(tmp.path()).iter().any(|l| l.starts_with("skill search")), "a search ran without a login");
}

#[tokio::test]
async fn a_missing_gh_and_one_without_the_skill_command_are_their_own_reasons() {
    let missing = Github::new(Cli { program: None, path_env: String::new() });
    assert_eq!(missing.search("pdf").await.unwrap_err(), SourceFailure::NotInstalled);
    let tmp = tempfile::tempdir().unwrap();
    let old = Github::new(fake(tmp.path(), 1, 0, Some(&fixture("gh_search_pdf.json"))));
    assert_eq!(old.search("pdf").await.unwrap_err(), SourceFailure::NoSkillCommand);
    assert_eq!(SourceFailure::NotInstalled.reason(), "not_installed");
    assert_eq!(SourceFailure::NoSkillCommand.reason(), "no_skill_command");
    assert_eq!(SourceFailure::NotSignedIn.reason(), "not_signed_in");
    assert_eq!(SourceFailure::Failed.reason(), "failed");
}

#[tokio::test]
async fn a_search_gh_refuses_or_garbles_is_failed_never_gh_text() {
    let tmp = tempfile::tempdir().unwrap();
    let refused = Github::new(fake(tmp.path(), 0, 0, None));
    assert_eq!(refused.search("pdf").await.unwrap_err(), SourceFailure::Failed);
    let garbled = tmp.path().join("garbled.json");
    std::fs::write(&garbled, "not json at all").unwrap();
    let tmp2 = tempfile::tempdir().unwrap();
    let source = Github::new(fake(tmp2.path(), 0, 0, Some(&garbled)));
    assert_eq!(source.search("pdf").await.unwrap_err(), SourceFailure::Failed);
}

/// A recording is a fixture of what the CLI said, not of a type's idea of it: five fields, descriptions cut to 90
/// characters, and nothing in it shaped like a token or an email. The login of whoever recorded it was checked by
/// hand against both files; a test cannot hold that string without becoming the leak.
#[test]
fn the_recordings_hold_five_fields_and_no_secret_shape() {
    let tokens = regex::Regex::new(r"(gh[opsur]_[A-Za-z0-9]{10,}|github_pat_[A-Za-z0-9_]{10,}|AKIA[0-9A-Z]{12,}|sk-[A-Za-z0-9]{20,})").unwrap();
    let email = regex::Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}").unwrap();
    for name in ["gh_search_pdf.json", "gh_search_git.json"] {
        let text = std::fs::read_to_string(fixture(name)).unwrap();
        assert!(!tokens.is_match(&text) && !email.is_match(&text), "{name} holds a secret shape");
        let rows: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
        assert!(!rows.is_empty(), "{name} is empty");
        for row in rows {
            let mut keys: Vec<&str> = row.as_object().unwrap().keys().map(String::as_str).collect();
            keys.sort_unstable();
            assert_eq!(keys, ["description", "path", "repo", "skillName", "stars"], "{name}");
            assert!(row["description"].as_str().unwrap().chars().count() <= 90, "{name}");
        }
    }
}

/// The Skills screen's search (`search`, entry 39) asks for the four fields it always did: a `gh` whose
/// `skill search --json` lacks `path` would refuse the new list and break that screen, not only the Agent's.
#[tokio::test]
async fn the_shared_search_does_not_ask_for_path_and_the_limited_one_does() {
    let tmp = tempfile::tempdir().unwrap();
    let gh = fake(tmp.path(), 0, 0, Some(&fixture("gh_search_pdf.json")));
    search(&gh, "pdf").await.unwrap();
    search_limited(&gh, "pdf", 8).await.unwrap();
    let searches: Vec<String> = logged(tmp.path()).into_iter().filter(|l| l.starts_with("skill search")).collect();
    assert_eq!(searches[0], "skill search --json skillName,repo,description,stars pdf");
    assert_eq!(searches[1], "skill search --json skillName,repo,description,stars,path --limit 8 pdf");
}
