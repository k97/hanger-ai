//! `vendor_cli::gh_skill` against `#!/bin/sh` fakes that print the fixtures in
//! `tests/fixtures/vendor_cli/gh` and log their argv. No test runs a real `gh`.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tauri_app_lib::skill_switch::ops::SkillPlaces;
use tauri_app_lib::vendor_cli::gh_skill::{list, preview, search, search_with, status, status_with, valid_repo, GhStatus};
use tauri_app_lib::vendor_cli::{Cli, VendorFailure};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/vendor_cli/gh").join(name)
}

/// A fake `gh` in `dir`. `skill --help` exits `help_exit`, `auth status`
/// exits `auth_exit`, `skill list` and `skill search` print their fixtures.
fn fake(dir: &Path, help_exit: i32, auth_exit: i32, list_fixture: &Path) -> Cli {
    let body = format!(
        "#!/bin/sh\necho \"$*\" >> \"{log}\"\ncase \"$1 $2\" in\n\
         \"skill --help\") cat \"{help}\"; exit {help_exit};;\n\
         \"auth status\") exit {auth_exit};;\n\
         \"skill list\") cat \"{list}\";;\n\
         \"skill search\") cat \"{search}\";;\n\
         \"skill preview\") echo previewed;;\nesac\n",
        log = dir.join("args.log").display(),
        help = fixture("help.txt").display(),
        list = list_fixture.display(),
        search = fixture("search.json").display(),
    );
    let program = dir.join("gh");
    std::fs::write(&program, body).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    Cli { program: Some(program), path_env: "/usr/bin:/bin".into() }
}

fn places(dir: &Path) -> SkillPlaces {
    SkillPlaces::under(dir.join("home"), &dir.join("data"))
}

#[tokio::test]
async fn gh_status_is_not_installed_without_a_program() {
    let gh = Cli { program: None, path_env: String::new() };
    assert_eq!(status(&gh).await, Ok(GhStatus::NotInstalled));
}

#[tokio::test]
async fn gh_status_is_no_skill_command_when_help_refuses() {
    let tmp = tempfile::tempdir().unwrap();
    let gh = fake(tmp.path(), 1, 0, &fixture("list.json"));
    assert_eq!(status(&gh).await, Ok(GhStatus::NoSkillCommand));
}

#[tokio::test]
async fn gh_status_is_not_signed_in_when_auth_status_refuses() {
    let tmp = tempfile::tempdir().unwrap();
    let gh = fake(tmp.path(), 0, 1, &fixture("list.json"));
    assert_eq!(status(&gh).await, Ok(GhStatus::NotSignedIn));
}

#[tokio::test]
async fn gh_status_is_ready() {
    let tmp = tempfile::tempdir().unwrap();
    let gh = fake(tmp.path(), 0, 0, &fixture("list.json"));
    assert_eq!(status(&gh).await, Ok(GhStatus::Ready));
}

#[tokio::test]
async fn list_parses_the_captured_fixture() {
    let tmp = tempfile::tempdir().unwrap();
    let gh = fake(tmp.path(), 0, 0, &fixture("list.json"));
    let rows: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(fixture("list.json")).unwrap()).unwrap();
    let user: Vec<_> = rows.iter().filter(|r| r["scope"] == "user").collect();

    let got = list(&gh, &places(tmp.path())).await.unwrap();

    assert_eq!(got.status, GhStatus::Ready);
    assert_eq!(got.count, user.len());
    assert_eq!(got.skills[0].name, user[0]["skillName"]);
    assert_eq!(got.skills[0].path, user[0]["path"]);
    assert_eq!(got.skills[0].pinned, user[0]["pinned"].as_bool().unwrap());
    assert_eq!(got.skills[0].version, None); // the fixture's "" for a local install
    assert_eq!(got.skills[0].source_url.as_deref(), user[0]["sourceURL"].as_str());
}

#[tokio::test]
async fn list_drops_project_scope_rows() {
    let tmp = tempfile::tempdir().unwrap();
    // The captured fixture holds one project and one user row for the same skill.
    let gh = fake(tmp.path(), 0, 0, &fixture("list.json"));
    let got = list(&gh, &places(tmp.path())).await.unwrap();
    assert_eq!(got.count, 1);
    assert!(!got.skills[0].path.starts_with("/private/"));

    let only_project = tmp.path().join("p.json");
    std::fs::write(&only_project, r#"[{"skillName":"x","scope":"project","pinned":false,"path":"/p/x"}]"#).unwrap();
    let gh = fake(tmp.path(), 0, 0, &only_project);
    assert_eq!(list(&gh, &places(tmp.path())).await.unwrap().count, 0);
}

#[tokio::test]
async fn list_of_a_program_that_fails_is_empty_with_its_status() {
    let tmp = tempfile::tempdir().unwrap();
    let gh = fake(tmp.path(), 1, 0, &fixture("list.json"));
    let got = list(&gh, &places(tmp.path())).await.unwrap();
    assert_eq!((got.status, got.count), (GhStatus::NoSkillCommand, 0));
}

#[tokio::test]
async fn search_parses_the_captured_fixture() {
    let tmp = tempfile::tempdir().unwrap();
    let gh = fake(tmp.path(), 0, 0, &fixture("list.json"));
    let rows: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(fixture("search.json")).unwrap()).unwrap();

    let got = search(&gh, "pdf").await.unwrap();

    assert_eq!(got.count, got.hits.len());
    assert_eq!(got.count, rows.len());
    assert_eq!(got.hits[0].repo, rows[0]["repo"]);
    assert_eq!(got.hits[0].stars, rows[0]["stars"].as_u64().unwrap());
}

#[tokio::test]
async fn search_refuses_a_leading_dash_without_spawning() {
    let tmp = tempfile::tempdir().unwrap();
    let gh = fake(tmp.path(), 0, 0, &fixture("list.json"));
    assert_eq!(search(&gh, "-x").await.unwrap_err(), VendorFailure::RefusedValue);
    assert!(!tmp.path().join("args.log").exists());
}

#[tokio::test]
async fn preview_returns_stdout() {
    let tmp = tempfile::tempdir().unwrap();
    let gh = fake(tmp.path(), 0, 0, &fixture("list.json"));
    assert_eq!(preview(&gh, "o/r", "pdf").await.unwrap().trim(), "previewed");
}

#[tokio::test]
async fn preview_refuses_bad_values_without_spawning() {
    for (repo, skill) in [("o/r;x", "pdf"), ("o/r", "-x")] {
        let tmp = tempfile::tempdir().unwrap();
        let gh = fake(tmp.path(), 0, 0, &fixture("list.json"));
        assert_eq!(preview(&gh, repo, skill).await.unwrap_err(), VendorFailure::RefusedValue);
        assert!(!tmp.path().join("args.log").exists(), "{repo} {skill}");
    }
}

#[test]
fn valid_repo_cases() {
    assert!(valid_repo("owner/repo"));
    for bad in ["owner", "a/b/c", "-o/r", "o/r;x", ""] {
        assert!(!valid_repo(bad), "{bad}");
    }
}

#[tokio::test]
async fn a_program_that_hangs_is_not_run() {
    let tmp = tempfile::tempdir().unwrap();
    let program = tmp.path().join("gh");
    std::fs::write(&program, "#!/bin/sh\nsleep 60\n").unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let gh = Cli { program: Some(program), path_env: "/usr/bin:/bin".into() };

    let got = search_with(&gh, "pdf", Duration::from_secs(1)).await;
    assert_eq!(got.unwrap_err(), VendorFailure::NotRun);
}

#[tokio::test]
async fn list_of_garbage_is_unparseable_not_empty() {
    let tmp = tempfile::tempdir().unwrap();
    let garbage = tmp.path().join("g.json");
    std::fs::write(&garbage, "not json").unwrap();
    let gh = fake(tmp.path(), 0, 0, &garbage);
    assert_eq!(list(&gh, &places(tmp.path())).await.unwrap_err(), VendorFailure::Unparseable);
}

#[tokio::test]
async fn a_status_check_that_times_out_is_not_run_not_a_wrong_state() {
    let tmp = tempfile::tempdir().unwrap();
    let program = tmp.path().join("gh");
    std::fs::write(&program, "#!/bin/sh\n[ \"$1\" = auth ] && sleep 60\nexit 0\n").unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let gh = Cli { program: Some(program), path_env: "/usr/bin:/bin".into() };
    let got = status_with(&gh, Duration::from_secs(1)).await;
    assert_eq!(got, Err(VendorFailure::NotRun));
}
