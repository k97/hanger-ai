//! `vendor_cli::gh_skill` against `#!/bin/sh` fakes that print the fixtures in
//! `tests/fixtures/vendor_cli/gh` and log their argv. No test runs a real `gh`.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tauri_app_lib::skill_switch::ops::SkillPlaces;
use tauri_app_lib::vendor_cli::gh_skill::{install, list, preview, update, search, search_with, status, status_with, valid_repo, GhStatus};
use tauri_app_lib::mcp::switch::apply::{load_command, CommandReceipt, ReverseProgram};
use tauri_app_lib::skill_switch::ops::kept_for;
use tauri_app_lib::vendor_cli::{can_undo, undo, Cli, UndoContext, VendorFailure};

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
    for bad in ["owner", "a/b/c", "-o/r", "o/r;x", "", "../..", "./r", "o/..", "o/.", ".../r"] {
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

/// A fake `gh` that writes: `skill install <repo> <name>` creates `<store>/<name>`
/// from `installed-SKILL.md` (unless `writes` is false), `skill update` appends
/// `update_edit` to its SKILL.md, and `skill list` prints `list_json`.
fn fake_writer(dir: &Path, list_json: &str, writes: bool, update_edit: &str) -> (Cli, SkillPlaces) {
    let places = places(dir);
    std::fs::create_dir_all(&places.store).unwrap();
    let list_file = dir.join("list-out.json");
    std::fs::write(&list_file, list_json).unwrap();
    let install_step = if writes {
        format!("mkdir -p \"{s}/$4\"; cp \"{md}\" \"{s}/$4/SKILL.md\"", s = places.store.display(), md = fixture("installed-SKILL.md").display())
    } else {
        ":".to_string()
    };
    let body = format!(
        "#!/bin/sh\necho \"$*\" >> \"{log}\"\ncase \"$1 $2\" in\n\
         \"skill --help\") exit 0;;\n\"auth status\") exit 0;;\n\
         \"skill list\") cat \"{list}\";;\n\
         \"skill install\") {install_step};;\n\
         \"skill update\") printf '%s' '{edit}' >> \"{s}/$3/SKILL.md\";;\nesac\n",
        log = dir.join("args.log").display(),
        list = list_file.display(),
        s = places.store.display(),
        edit = update_edit,
    );
    let program = dir.join("gh");
    std::fs::write(&program, body).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    (Cli { program: Some(program), path_env: "/usr/bin:/bin".into() }, places)
}

fn user_row(places: &SkillPlaces, pinned: bool, source: Option<&str>) -> String {
    let source = source.map_or("null".to_string(), |s| format!("\"{s}\""));
    format!(
        r#"[{{"skillName":"pdf","sourceURL":{source},"scope":"user","version":"v1","pinned":{pinned},"path":"{}/pdf"}}]"#,
        places.store.display()
    )
}

fn seed_pdf(places: &SkillPlaces) {
    std::fs::create_dir_all(places.store.join("pdf")).unwrap();
    std::fs::write(places.store.join("pdf/SKILL.md"), "one").unwrap();
}

#[tokio::test]
async fn install_runs_the_exact_argv() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "");
    install(&gh, &places, &tmp.path().join("cmds"), "owner/repo", "pdf").await.unwrap();
    let log = std::fs::read_to_string(tmp.path().join("args.log")).unwrap();
    assert!(log.lines().any(|l| l == "skill install owner/repo pdf --agent universal --scope user"), "{log}");
}

#[tokio::test]
async fn install_lands_switchable() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "");
    let got = install(&gh, &places, &tmp.path().join("cmds"), "owner/repo", "pdf").await.unwrap();
    assert_eq!(got.read_only, None);
    assert_eq!(PathBuf::from(&got.path), places.store.join("pdf"));
    assert_eq!(got.name, "pdf");
}

#[tokio::test]
async fn install_refuses_a_taken_name_without_spawning() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "");
    seed_pdf(&places);
    assert_eq!(install(&gh, &places, &tmp.path().join("cmds"), "owner/repo", "pdf").await.unwrap_err(), VendorFailure::AlreadyThere);
    assert!(!tmp.path().join("args.log").exists());
}

#[tokio::test]
async fn install_refuses_gh_version_syntax_without_spawning() {
    // `pdf@v1` would be checked as a free slot, then gh installs `pdf` itself.
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "");
    assert_eq!(install(&gh, &places, &tmp.path().join("cmds"), "owner/repo", "pdf@v1").await.unwrap_err(), VendorFailure::RefusedValue);
    assert!(!tmp.path().join("args.log").exists());
}

#[tokio::test]
async fn list_gives_switch_info_for_a_folder_in_the_store() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "");
    seed_pdf(&places);
    std::fs::write(tmp.path().join("list-out.json"), user_row(&places, false, Some("https://x/y"))).unwrap();
    let got = list(&gh, &places).await.unwrap();
    assert!(got.skills[0].switch.is_some());
}

#[tokio::test]
async fn install_refuses_a_dash_skill_without_spawning() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "");
    assert_eq!(install(&gh, &places, &tmp.path().join("cmds"), "owner/repo", "--all").await.unwrap_err(), VendorFailure::RefusedValue);
    assert_eq!(install(&gh, &places, &tmp.path().join("cmds"), "o/r;x", "pdf").await.unwrap_err(), VendorFailure::RefusedValue);
    assert!(!tmp.path().join("args.log").exists());
}

#[tokio::test]
async fn install_that_writes_nothing_is_unparseable() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", false, "");
    assert_eq!(install(&gh, &places, &tmp.path().join("cmds"), "owner/repo", "pdf").await.unwrap_err(), VendorFailure::Unparseable);
}

#[tokio::test]
async fn update_reports_changed_when_the_tree_moves() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "two");
    seed_pdf(&places);
    std::fs::write(tmp.path().join("list-out.json"), user_row(&places, false, Some("https://github.com/o/r"))).unwrap();
    let got = update(&gh, &places, &tmp.path().join("cmds"), "pdf").await.unwrap();
    assert!(got.changed);
    assert_eq!(got.previous_version.as_deref(), Some("v1"));
    let log = std::fs::read_to_string(tmp.path().join("args.log")).unwrap();
    let want = format!("skill update pdf --dir {}", places.store.display());
    assert!(log.lines().any(|l| l == want), "{log}");
}

#[tokio::test]
async fn update_reports_unchanged_when_it_does_not() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "");
    seed_pdf(&places);
    std::fs::write(tmp.path().join("list-out.json"), user_row(&places, false, Some("https://github.com/o/r"))).unwrap();
    assert!(!update(&gh, &places, &tmp.path().join("cmds"), "pdf").await.unwrap().changed);
}

#[tokio::test]
async fn update_refuses_a_pinned_unlisted_or_sourceless_skill() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "x");
    seed_pdf(&places);
    for json in [user_row(&places, true, Some("https://github.com/o/r")), user_row(&places, false, None), "[]".to_string()] {
        std::fs::write(tmp.path().join("list-out.json"), json).unwrap();
        assert_eq!(update(&gh, &places, &tmp.path().join("cmds"), "pdf").await.unwrap_err(), VendorFailure::NotUndoable);
    }
    let log = std::fs::read_to_string(tmp.path().join("args.log")).unwrap();
    assert!(!log.contains("skill update"), "{log}");
}

fn row(path: &Path, pinned: bool) -> String {
    format!(
        r#"{{"skillName":"pdf","sourceURL":"https://github.com/o/r","scope":"user","version":"v1","pinned":{pinned},"path":"{}"}}"#,
        path.display()
    )
}

#[tokio::test]
async fn update_reads_the_stores_own_row_not_another_engines() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "two");
    seed_pdf(&places);
    let other = tmp.path().join("home/.claude/skills/pdf");
    let store_row = places.store.join("pdf");

    // Only the other engine's copy is pinned: the store's is updated.
    std::fs::write(tmp.path().join("list-out.json"), format!("[{},{}]", row(&other, true), row(&store_row, false))).unwrap();
    assert!(update(&gh, &places, &tmp.path().join("cmds"), "pdf").await.unwrap().changed);

    // The store's copy is pinned and the other is not: refused, nothing spawned.
    std::fs::remove_file(tmp.path().join("args.log")).unwrap();
    std::fs::write(tmp.path().join("list-out.json"), format!("[{},{}]", row(&other, false), row(&store_row, true))).unwrap();
    assert_eq!(update(&gh, &places, &tmp.path().join("cmds"), "pdf").await.unwrap_err(), VendorFailure::NotUndoable);
    assert!(!std::fs::read_to_string(tmp.path().join("args.log")).unwrap().contains("skill update"));

    // Only another engine lists it: NotUndoable.
    std::fs::write(tmp.path().join("list-out.json"), format!("[{}]", row(&other, false))).unwrap();
    assert_eq!(update(&gh, &places, &tmp.path().join("cmds"), "pdf").await.unwrap_err(), VendorFailure::NotUndoable);
}

#[tokio::test]
async fn update_refuses_a_name_two_store_folders_answer_to() {
    // Dev review finding 1: a folder `terraform` whose frontmatter says `name: pdf` is listed as `pdf` beside the real `pdf`.
    // `gh skill update pdf --dir <store>` would answer to both, so Hanger refuses with a code of its own and spawns nothing.
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "two");
    seed_pdf(&places);
    std::fs::create_dir_all(places.store.join("terraform")).unwrap();
    let rows = format!("[{},{}]", row(&places.store.join("pdf"), false), row(&places.store.join("terraform"), false));
    std::fs::write(tmp.path().join("list-out.json"), rows).unwrap();
    assert_eq!(update(&gh, &places, &tmp.path().join("cmds"), "pdf").await.unwrap_err(), VendorFailure::AmbiguousName);
    assert_eq!(VendorFailure::AmbiguousName.code(), "ambiguous_name");
    assert!(!std::fs::read_to_string(tmp.path().join("args.log")).unwrap().contains("skill update"));
    // A same-named copy in another engine's folder is outside `--dir`, so it is not an ambiguity (the existing test's case).
    let other = tmp.path().join("home/.claude/skills/pdf");
    std::fs::write(tmp.path().join("list-out.json"), format!("[{},{}]", row(&other, false), row(&places.store.join("pdf"), false))).unwrap();
    assert!(update(&gh, &places, &tmp.path().join("cmds"), "pdf").await.is_ok());
}

#[tokio::test]
async fn update_refuses_a_name_that_is_not_a_store_name_without_spawning() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "");
    for name in ["../x", "a/b", ".hidden", ".."] {
        assert_eq!(update(&gh, &places, &tmp.path().join("cmds"), name).await.unwrap_err(), VendorFailure::RefusedValue, "{name}");
    }
    assert!(!tmp.path().join("args.log").exists());
}

fn cmds(dir: &Path) -> PathBuf {
    dir.join("cmds")
}

fn ctx(gh: Cli, places: &SkillPlaces, dir: &Path) -> UndoContext {
    UndoContext { gh, claude: Cli { program: None, path_env: String::new() }, places: places.clone(), projects: vec![], receipts: cmds(dir) }
}

fn receipt_of(program: ReverseProgram, reverse: &[&str]) -> CommandReceipt {
    CommandReceipt {
        id: format!("cmd:{}", uuid::Uuid::new_v4()),
        at_ms: 1,
        what: "gh skill · install · pdf".into(),
        program,
        reverse_args: reverse.iter().map(|s| s.to_string()).collect(),
        reverse_stdin_stash: None,
    }
}

#[tokio::test]
async fn install_records_a_skill_switch_receipt() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "");
    let got = install(&gh, &places, &cmds(tmp.path()), "owner/repo", "pdf").await.unwrap();
    let r = load_command(&cmds(tmp.path()), got.receipt_id.as_deref().unwrap()).unwrap();
    assert_eq!(r.program, ReverseProgram::SkillSwitch);
    assert_eq!(r.reverse_args, ["skill:pdf"]);
    assert_eq!(r.what, "gh skill · install · pdf");
}

#[tokio::test]
async fn undo_of_an_install_keeps_the_skill() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "");
    let got = install(&gh, &places, &cmds(tmp.path()), "owner/repo", "pdf").await.unwrap();
    let r = load_command(&cmds(tmp.path()), got.receipt_id.as_deref().unwrap()).unwrap();
    let reply = undo(&r, &ctx(gh, &places, tmp.path())).await.unwrap();
    assert!(reply.receipt_id.unwrap().starts_with("kept:"));
    assert!(!places.store.join("pdf").exists());
    assert_eq!(kept_for(&places).count, 1);
}

#[tokio::test]
async fn a_changed_update_records_a_receipt_with_no_reverse() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "two");
    seed_pdf(&places);
    // gh records a branch ref as the version, and `install name@ref` pins, so no reverse is built.
    std::fs::write(tmp.path().join("list-out.json"), user_row(&places, false, Some("https://github.com/o/r.git"))).unwrap();
    let got = update(&gh, &places, &cmds(tmp.path()), "pdf").await.unwrap();
    let r = load_command(&cmds(tmp.path()), got.receipt_id.as_deref().unwrap()).unwrap();
    assert_eq!(r.program, ReverseProgram::Gh);
    assert!(r.reverse_args.is_empty());
    assert!(!got.undoable);
}

#[tokio::test]
async fn update_from_a_local_source_has_no_reverse() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "two");
    seed_pdf(&places);
    std::fs::write(tmp.path().join("list-out.json"), user_row(&places, false, Some("/Users/k/skills/pdf"))).unwrap();
    let got = update(&gh, &places, &cmds(tmp.path()), "pdf").await.unwrap();
    let r = load_command(&cmds(tmp.path()), got.receipt_id.as_deref().unwrap()).unwrap();
    assert!(r.reverse_args.is_empty());
    // The receipt is kept, but there is no way back, and the reply says so.
    assert!(!got.undoable);
}

#[tokio::test]
async fn an_unchanged_update_records_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "");
    seed_pdf(&places);
    std::fs::write(tmp.path().join("list-out.json"), user_row(&places, false, Some("https://github.com/o/r"))).unwrap();
    assert_eq!(update(&gh, &places, &cmds(tmp.path()), "pdf").await.unwrap().receipt_id, None);
    assert_eq!(std::fs::read_dir(cmds(tmp.path())).unwrap().count(), 0); // the folder is made first; nothing is in it
}

#[tokio::test]
async fn undo_of_a_skill_switch_refuses_a_bad_key() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "");
    for bad in [&["skill:../x"][..], &["pdf"], &["skill:pdf", "skill:x"]] {
        let r = receipt_of(ReverseProgram::SkillSwitch, bad);
        assert_eq!(undo(&r, &ctx(gh.clone(), &places, tmp.path())).await.unwrap_err(), VendorFailure::RefusedValue);
    }
}

#[tokio::test]
async fn undo_with_no_reverse_is_not_undoable() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "");
    for program in [ReverseProgram::Gh, ReverseProgram::SkillSwitch] {
        let r = receipt_of(program, &[]);
        assert_eq!(undo(&r, &ctx(gh.clone(), &places, tmp.path())).await.unwrap_err(), VendorFailure::NotUndoable);
    }
    let r = receipt_of(ReverseProgram::Claude, &["mcp", "add-json", "x"]);
    assert_eq!(undo(&r, &ctx(gh, &places, tmp.path())).await.unwrap_err(), VendorFailure::NotUndoable);
}

#[tokio::test]
async fn a_relative_receipts_path_is_refused_before_anything_spawns() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "two");
    assert_eq!(install(&gh, &places, Path::new("cmds"), "owner/repo", "pdf").await.unwrap_err(), VendorFailure::RefusedValue);
    seed_pdf(&places);
    std::fs::write(tmp.path().join("list-out.json"), user_row(&places, false, Some("https://github.com/o/r"))).unwrap();
    assert_eq!(update(&gh, &places, Path::new("cmds"), "pdf").await.unwrap_err(), VendorFailure::RefusedValue);
    assert!(!tmp.path().join("args.log").exists());
}

#[tokio::test]
async fn undo_of_a_claude_shape_hanger_does_not_write_is_refused_and_spawns_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "");
    for args in [&["plugin", "install", "x@y"][..], &["plugin", "marketplace", "add", "evil/x"]] {
        let r = receipt_of(ReverseProgram::Claude, args);
        let mut c = ctx(gh.clone(), &places, tmp.path());
        c.claude = gh.clone();
        assert_eq!(undo(&r, &c).await.unwrap_err(), VendorFailure::RefusedValue);
    }
    assert!(!tmp.path().join("args.log").exists());
}

#[tokio::test]
async fn undo_of_any_gh_receipt_is_not_undoable_and_spawns_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let (gh, places) = fake_writer(tmp.path(), "[]", true, "");
    let store = places.store.to_str().unwrap().to_string();
    let cases: Vec<Vec<&str>> = vec![
        vec!["skill", "install", "o/r", "pdf@v1", "--agent", "universal", "--scope", "user", "--force"],
        vec!["skill", "update", "pdf", "--dir", &store],
        vec!["skill", "publish", "o/r"],
    ];
    for args in cases {
        let r = receipt_of(ReverseProgram::Gh, &args);
        assert_eq!(undo(&r, &ctx(gh.clone(), &places, tmp.path())).await.unwrap_err(), VendorFailure::NotUndoable, "{args:?}");
    }
    assert!(!tmp.path().join("args.log").exists());
}

#[tokio::test]
async fn can_undo_is_true_exactly_when_undo_does_not_refuse_the_receipt() {
    for program in [ReverseProgram::Gh, ReverseProgram::Claude, ReverseProgram::SkillSwitch] {
        for args in [&[][..], &["skill:pdf"], &["not", "a", "skill"]] {
            // A fresh store each time, with the skill in it, so an accepted receipt can finish.
            let tmp = tempfile::tempdir().unwrap();
            let (gh, places) = fake_writer(tmp.path(), "[]", true, "");
            seed_pdf(&places);
            let r = receipt_of(program, args);
            let got = undo(&r, &ctx(gh, &places, tmp.path())).await;
            if can_undo(&r) {
                assert!(got.is_ok(), "{program:?} {args:?}: can_undo but undo said {got:?}");
            } else {
                assert!(
                    matches!(got, Err(VendorFailure::NotUndoable | VendorFailure::RefusedValue)),
                    "{program:?} {args:?}: not can_undo but undo said {got:?}"
                );
            }
        }
    }
}
