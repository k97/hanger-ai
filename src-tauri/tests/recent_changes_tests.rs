//! `recent`: every write Hanger made, newest first, with Undo and restore.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use tauri_app_lib::mcp::switch::apply::{self, KeyEdit};
use tauri_app_lib::mcp::switch::ops::{self, ClaudeCli, SwitchFailure, SwitchPlaces};
use tauri_app_lib::preferences::sanitise_path;
use tauri_app_lib::recent::{self, ChangeSource, Direction, Via};
use tauri_app_lib::skill_switch::ops::{self as skill_ops, SkillPlaces};

const SWITCH_COMMAND: &str = "switch-marker-command";
const SWITCH_ARG: &str = "switch-marker-arg";
const SWITCH_ENV_NAME: &str = "SWITCH_MARKER_SETTING";
const SWITCH_ENV_VALUE: &str = "switch-marker-env-value";
const SWITCH_MARKERS: [&str; 4] = [SWITCH_COMMAND, SWITCH_ARG, SWITCH_ENV_NAME, SWITCH_ENV_VALUE];

const MARKED_CODEX: &str = "# kept\n[mcp_servers.alpha]\ncommand = \"switch-marker-command\"\nargs = [\"switch-marker-arg\"]\n\n[mcp_servers.alpha.env]\nSWITCH_MARKER_SETTING = \"switch-marker-env-value\"\n\n[mcp_servers.beta]\ncommand = \"beta-server\"\n";
const MARKED_CLAUDE: &str = r#"{
  "mcpServers": {
    "alpha": {
      "command": "switch-marker-command",
      "args": ["switch-marker-arg"],
      "env": { "SWITCH_MARKER_SETTING": "switch-marker-env-value" }
    }
  }
}
"#;

struct Bench {
    _dir: tempfile::TempDir,
    root: PathBuf,
    places: SwitchPlaces,
    skills: SkillPlaces,
}

fn bench(home_file: &str, body: &str) -> Bench {
    std::env::remove_var("CLAUDE_CONFIG_DIR");
    std::env::remove_var("CODEX_HOME");
    let dir = tempfile::tempdir().expect("temp dir");
    let root = fs::canonicalize(dir.path()).expect("real temp dir");
    let file = root.join("home").join(home_file);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, body).unwrap();
    let switch = root.join("data").join("switch");
    let places = SwitchPlaces { home: root.join("home"), system: root.join("system"), backups: switch.join("backups"), stash: switch.join("stash"), commands: root.join("data").join("commands"), data_dir: root.join("data") };
    let skills = SkillPlaces::under(root.join("home"), &root.join("data"));
    Bench { _dir: dir, root, places, skills }
}

impl Bench {
    fn file(&self, home_file: &str) -> PathBuf {
        self.places.home.join(home_file)
    }

    /// A stand-in for `claude` that removes and adds a user-scope server the
    /// way the real one does, and prints the fixture's values while it does.
    fn fake_claude(&self) -> ClaudeCli {
        let quoted = |path: &Path| {
            let text = path.to_str().expect("a UTF-8 temp path");
            assert!(!text.contains('\''), "the temp path cannot be quoted: {text}");
            format!("'{text}'")
        };
        let config = quoted(&self.file(".claude.json"));
        let script = format!(
            "#!/bin/sh
printf 'Handling %s: {SWITCH_COMMAND} {SWITCH_ARG} {SWITCH_ENV_NAME}={SWITCH_ENV_VALUE}\\n' \"$3\"
case \"$CLAUDE_CONFIG_DIR\" in
  */.preflight-*)
    {{ printf '{{\"mcpServers\": {{\"%s\": ' \"$3\"; cat; printf '}}}}'; }} > \"$CLAUDE_CONFIG_DIR/.claude.json\"
    exit 0 ;;
esac
if [ \"$2\" = remove ]; then
  printf '{{\"mcpServers\": {{}}}}' > {config}
else
  {{ printf '{{\"mcpServers\": {{\"%s\": ' \"$3\"; cat; printf '}}}}'; }} > {config}
fi
"
        );
        let program = self.root.join("bin").join("claude");
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(&program, script).unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        ClaudeCli { program: Some(program), path_env: "/usr/bin:/bin".to_string() }
    }
}

fn no_cli() -> ClaudeCli {
    ClaudeCli { program: None, path_env: String::new() }
}

/// A Codex home with beta switched off: one receipt.
async fn codex_beta_off(b: &Bench) -> PathBuf {
    let file = b.file(".codex/config.toml");
    let key = format!("{}:beta", file.display());
    ops::set_enabled_for(&b.places, &no_cli(), "codex", &key, false, |_| None).await.expect("off");
    file
}

#[tokio::test]
async fn a_codex_switch_is_a_change_with_its_engine_and_server() {
    let b = bench(".codex/config.toml", MARKED_CODEX);
    codex_beta_off(&b).await;
    let list = recent::list(&b.places, &b.skills);
    assert_eq!(list.count, 1);
    let c = &list.changes[0];
    assert_eq!(c.source, ChangeSource::File);
    assert_eq!(c.engine_id.as_deref(), Some("codex"));
    assert_eq!(c.engine_name.as_deref(), Some("Codex"));
    assert_eq!(c.name.as_deref(), Some("beta"));
    assert_eq!(c.direction, Direction::Off);
    assert_eq!(c.via, Via::Switch);
    assert!(c.undoable && c.restorable);
    assert_eq!(c.path, "<sanitised>/config.toml");
    assert!(c.id.starts_with("file:"), "{}", c.id);
}

#[tokio::test]
async fn undo_from_recent_changes_takes_the_switch_back() {
    let b = bench(".codex/config.toml", MARKED_CODEX);
    let file = codex_beta_off(&b).await;
    let first = recent::list(&b.places, &b.skills);
    let reply = recent::undo(&b.places, &b.skills, &first.changes[0].id).expect("undo");
    assert_eq!(fs::read_to_string(&file).unwrap(), MARKED_CODEX);
    assert_eq!(reply.changes.count, 2);
    assert!(reply.receipt_id.starts_with("file:"));
    let newest = &reply.changes.changes[0];
    assert_eq!(newest.id, reply.receipt_id);
    assert_eq!((newest.via, newest.direction, newest.undoable), (Via::Undo, Direction::On, true));
}

#[tokio::test]
async fn restore_from_recent_changes_puts_back_an_older_copy() {
    let b = bench(".codex/config.toml", MARKED_CODEX);
    let file = codex_beta_off(&b).await;
    let key = format!("{}:beta", file.display());
    // An edit between the off and the on, so the on writes the key rather
    // than giving back the bytes the off replaced (T33). Without it the file
    // already equals the older copy, and Restore rightly refuses as "same as now".
    let off_text = fs::read_to_string(&file).unwrap();
    fs::write(&file, format!("{off_text}# edited by hand\n")).unwrap();
    ops::set_enabled_for(&b.places, &no_cli(), "codex", &key, true, |_| None).await.expect("on");
    let list = recent::list(&b.places, &b.skills);
    assert_eq!(list.count, 2);
    let older = list.changes[1].id.clone();
    assert!(list.changes[1].restorable);
    let reply = recent::restore(&b.places, &b.skills, &older).expect("restore");
    assert_eq!(fs::read_to_string(&file).unwrap(), MARKED_CODEX);
    let newest = &reply.changes.changes[0];
    assert_eq!((newest.via, newest.direction), (Via::Restore, Direction::Unknown));
}

#[test]
fn a_key_write_shows_its_project() {
    let b = bench(".claude.json", "{}");
    let project = b.root.join("app");
    let project = project.to_str().unwrap().to_string();
    let body = format!("{{\"projects\": {{\"{project}\": {{\"disabledMcpServers\": []}}}}}}\n");
    let path = b.file(".claude.json");
    fs::write(&path, body).unwrap();
    let edit = KeyEdit { key_path: vec!["projects".into(), project.clone(), "disabledMcpServers".into()], member: "github".into(), present: true };
    apply::set_member(&path, &edit, &b.places.backups, "claude-code · github · off · in project").unwrap().expect("a write");
    let list = recent::list(&b.places, &b.skills);
    assert_eq!(list.count, 1);
    let c = &list.changes[0];
    assert_eq!(c.source, ChangeSource::Key);
    assert_eq!(c.engine_id.as_deref(), Some("claude-code"));
    assert_eq!(c.direction, Direction::Off);
    assert_eq!(c.name.as_deref(), Some("github"));
    assert_eq!(c.project.as_deref(), Some(sanitise_path(&project).as_str()));
    assert!(!c.restorable);
}

#[tokio::test]
async fn kept_skills_and_kept_servers_are_listed() {
    let b = bench(".claude.json", MARKED_CLAUDE);
    let skill = b.places.home.join(".agents/skills/demo");
    fs::create_dir_all(&skill).unwrap();
    fs::write(skill.join("SKILL.md"), "---\nname: demo\ndescription: d\n---\nbody\n").unwrap();
    skill_ops::set_enabled_for(&b.skills, &[], "skill:demo", false).expect("skill off");
    let claude = b.fake_claude();
    let key = format!("{}:alpha", b.file(".claude.json").display());
    ops::set_enabled_for(&b.places, &claude, "claude-code", &key, false, |_| None).await.expect("server off");

    let list = recent::list(&b.places, &b.skills);
    let kept_skill = list.changes.iter().find(|c| c.source == ChangeSource::KeptSkill).expect("a kept skill");
    let uuid = &skill_ops::kept_for(&b.skills).skills[0].key["kept-skill:".len()..];
    assert_eq!(kept_skill.name.as_deref(), Some("demo"));
    assert_eq!(kept_skill.id, format!("kept:{uuid}"));
    assert!(kept_skill.undoable);
    let kept_server = list.changes.iter().find(|c| c.source == ChangeSource::KeptServer).expect("a kept server");
    let stash = ops::kept_off_for(&b.places).servers[0].key["stash:".len()..].to_string();
    assert_eq!(kept_server.engine_id.as_deref(), Some("claude-code"));
    assert_eq!(kept_server.id, format!("kept:{stash}"));
    assert_eq!(kept_server.name.as_deref(), Some("alpha"));
    assert!(kept_server.undoable && !kept_server.restorable);
    for c in [kept_skill, kept_server] {
        assert_eq!((c.via, c.direction), (Via::Switch, Direction::Off));
        assert_eq!(c.path, "");
    }
}

#[tokio::test]
async fn only_receipt_ids_are_undone_or_restored_here() {
    let b = bench(".codex/config.toml", MARKED_CODEX);
    let file = codex_beta_off(&b).await;
    let before = fs::read_to_string(&file).unwrap();
    assert_eq!(recent::undo(&b.places, &b.skills, "kept:x").unwrap_err(), SwitchFailure::NotUndoable);
    assert_eq!(recent::restore(&b.places, &b.skills, "file:nope").unwrap_err(), SwitchFailure::NotUndoable);
    assert_eq!(recent::undo(&b.places, &b.skills, "../../etc").unwrap_err(), SwitchFailure::NotUndoable);
    assert_eq!(recent::undo(&b.places, &b.skills, "file:../../etc").unwrap_err(), SwitchFailure::NotUndoable);
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
}

#[tokio::test]
async fn nothing_from_a_config_file_reaches_recent_changes() {
    let b = bench(".codex/config.toml", MARKED_CODEX);
    let file = codex_beta_off(&b).await;
    let key = format!("{}:alpha", file.display());
    ops::set_enabled_for(&b.places, &no_cli(), "codex", &key, false, |_| None).await.expect("alpha off");
    let first = recent::list(&b.places, &b.skills);
    let reply = recent::undo(&b.places, &b.skills, &first.changes[0].id).expect("undo");
    for text in [serde_json::to_string(&first).unwrap(), serde_json::to_string(&reply).unwrap()] {
        for marker in SWITCH_MARKERS {
            assert!(!text.contains(marker), "{marker} reached Recent changes: {text}");
        }
        assert!(!text.contains(" · "), "a receipt's `what` crossed raw: {text}");
    }
}

/// The newest entry of the list.
fn newest(b: &Bench) -> tauri_app_lib::recent::RecentChange {
    recent::list(&b.places, &b.skills).changes.remove(0)
}

#[tokio::test]
async fn nested_undo_and_restore_receipts_read_by_their_outermost_step_and_parity() {
    let b = bench(".codex/config.toml", MARKED_CODEX);
    codex_beta_off(&b).await;
    let shape = |c: &tauri_app_lib::recent::RecentChange| (c.engine_id.clone(), c.name.clone(), c.direction, c.via);
    let beta = |d, v| (Some("codex".to_string()), Some("beta".to_string()), d, v);

    let u1 = recent::undo(&b.places, &b.skills, &newest(&b).id).expect("undo");
    assert_eq!(shape(&u1.changes.changes[0]), beta(Direction::On, Via::Undo));
    // undo · undo · codex · beta · off: two flips keep the direction.
    let u2 = recent::undo(&b.places, &b.skills, &u1.receipt_id).expect("undo of the undo");
    assert_eq!(shape(&u2.changes.changes[0]), beta(Direction::Off, Via::Undo));
    // restore · undo · undo · ...: a restore says nothing of direction.
    let r = recent::restore(&b.places, &b.skills, &u2.receipt_id).expect("restore of an undo");
    assert_eq!(shape(&r.changes.changes[0]), beta(Direction::Unknown, Via::Restore));
    // undo · restore · ...: still Undo, still Unknown.
    let ur = recent::undo(&b.places, &b.skills, &r.receipt_id).expect("undo of the restore");
    assert_eq!(shape(&ur.changes.changes[0]), beta(Direction::Unknown, Via::Undo));

    // The same parity for a receipt that says "on": a fresh home, off, on, then undo twice.
    let b = bench(".codex/config.toml", MARKED_CODEX);
    let file = codex_beta_off(&b).await;
    let key = format!("{}:beta", file.display());
    ops::set_enabled_for(&b.places, &no_cli(), "codex", &key, true, |_| None).await.expect("on");
    assert_eq!(shape(&newest(&b)), beta(Direction::On, Via::Switch));
    let u1 = recent::undo(&b.places, &b.skills, &newest(&b).id).expect("undo of the on");
    assert_eq!(shape(&u1.changes.changes[0]), beta(Direction::Off, Via::Undo));
    let u2 = recent::undo(&b.places, &b.skills, &u1.receipt_id).expect("undo of the undo");
    assert_eq!(shape(&u2.changes.changes[0]), beta(Direction::On, Via::Undo));
}

#[test]
fn an_engine_hanger_does_not_know_lists_with_no_engine_or_name() {
    let b = bench(".claude.json", "{}");
    let path = b.file(".claude.json");
    fs::write(&path, "{\"projects\": {\"/p\": {\"disabledMcpServers\": []}}}\n").unwrap();
    let edit = KeyEdit { key_path: vec!["projects".into(), "/p".into(), "disabledMcpServers".into()], member: "x".into(), present: true };
    apply::set_member(&path, &edit, &b.places.backups, "nobody-engine · x · off").unwrap().expect("a write");
    let c = newest(&b);
    assert_eq!((c.engine_id, c.engine_name, c.name, c.direction), (None, None, None, Direction::Unknown));
    assert_eq!(c.via, Via::Switch);
}

fn command_receipt(b: &Bench, uuid: &str, what: &str, reverse_args: &[&str], stash: Option<&str>) {
    command_receipt_at(b, uuid, 4_000_000_000_000, what, reverse_args, stash);
}

fn command_receipt_at(b: &Bench, uuid: &str, at_ms: i64, what: &str, reverse_args: &[&str], stash: Option<&str>) {
    command_receipt_by(b, uuid, at_ms, what, apply::ReverseProgram::Claude, reverse_args, stash);
}

fn command_receipt_by(b: &Bench, uuid: &str, at_ms: i64, what: &str, program: apply::ReverseProgram, reverse_args: &[&str], stash: Option<&str>) {
    let receipt = apply::CommandReceipt {
        id: format!("cmd:{uuid}"),
        at_ms,
        what: what.to_string(),
        program,
        reverse_args: reverse_args.iter().map(|a| a.to_string()).collect(),
        reverse_stdin_stash: stash.map(String::from),
    };
    apply::record_command(&apply::command_receipts_dir(&b.root.join("data")), &receipt).expect("record");
}

#[test]
fn a_claude_command_receipt_is_listed_without_an_undo() {
    let b = bench(".codex/config.toml", MARKED_CODEX);
    let uuid = "00000000-0000-4000-8000-0000000000c1";
    command_receipt(&b, uuid, "claude-code · remove · github", &["mcp", "add-json", "github", "-", "--scope", "user"], Some("stash-secret-id"));
    let list = recent::list(&b.places, &b.skills);
    assert_eq!(list.count, 1);
    let c = &list.changes[0];
    assert_eq!(c.source, ChangeSource::VendorCli);
    assert_eq!(c.id, format!("cmd:{uuid}"));
    assert_eq!(c.engine_id.as_deref(), Some("claude-code"));
    assert_eq!(c.name.as_deref(), Some("github"));
    assert_eq!((c.direction, c.via), (Direction::Unknown, Via::Switch));
    assert!(!c.undoable, "a Claude MCP receipt has no Undo until P3");
    assert!(!c.restorable);
    let text = serde_json::to_string(&list).unwrap();
    for leak in ["add-json", "--scope", "stash-secret-id", " · "] {
        assert!(!text.contains(leak), "{leak} reached Recent changes: {text}");
    }
}

#[test]
fn a_vendor_row_carries_its_verb_and_every_other_row_none() {
    let b = bench(".codex/config.toml", MARKED_CODEX);
    command_receipt(&b, "00000000-0000-4000-8000-0000000000f1", "claude-code · disable · x@m", &["x"], None);
    let list = recent::list(&b.places, &b.skills);
    assert_eq!(list.changes[0].verb.as_deref(), Some("disable"));
    assert_eq!(list.changes[0].name.as_deref(), Some("x@m"));
    let file = bench(".codex/config.toml", MARKED_CODEX);
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(codex_beta_off(&file));
    let rows = recent::list(&file.places, &file.skills).changes;
    assert!(!rows.is_empty() && rows.iter().all(|c| c.verb.is_none()));
}

#[test]
fn a_command_receipt_from_another_tool_has_no_engine() {
    let b = bench(".codex/config.toml", MARKED_CODEX);
    command_receipt(&b, "00000000-0000-4000-8000-0000000000c3", "gh skill · install · pdf", &["x"], None);
    let c = recent::list(&b.places, &b.skills).changes.remove(0);
    assert_eq!((c.engine_id, c.engine_name, c.name), (None, None, Some("pdf".to_string())));
}

#[test]
fn a_vendor_row_is_undoable_exactly_when_vendor_cli_would_take_it_back() {
    use apply::ReverseProgram::{Claude, Gh, SkillSwitch};
    let b = bench(".codex/config.toml", MARKED_CODEX);
    let cases: [(&str, apply::ReverseProgram, &[&str], bool); 8] = [
        ("c1", SkillSwitch, &["skill:pdf"], true),
        ("c2", SkillSwitch, &[], false),
        ("c3", SkillSwitch, &["--not-a-skill"], false),
        ("c4", Gh, &["skill", "uninstall", "pdf"], false),
        ("c5", Claude, &["mcp", "remove", "github"], false),
        ("c6", Claude, &[], false),
        ("c7", Claude, &["plugin", "disable", "a@m", "--scope", "user", "--json"], true),
        ("c8", Claude, &["plugin", "update", "a@m", "--scope", "user", "--json"], false),
    ];
    for (n, program, args, _) in &cases {
        command_receipt_by(&b, &format!("00000000-0000-4000-8000-0000000000{n}"), 4_000_000_000_000, "gh skill · install · pdf", *program, args, None);
    }
    let list = recent::list(&b.places, &b.skills);
    for (n, _, args, want) in &cases {
        let id = format!("cmd:00000000-0000-4000-8000-0000000000{n}");
        let row = list.changes.iter().find(|c| c.id == id).expect("row");
        assert_eq!((row.undoable, row.restorable), (*want, false), "{n} {args:?}");
    }
}

#[test]
fn places_under_a_data_dir_remember_it() {
    let data = Path::new("/somewhere/data");
    assert_eq!(SwitchPlaces::under(PathBuf::from("/h"), PathBuf::from("/"), data).data_dir(), data);
}

#[test]
fn a_relative_data_dir_lists_no_vendor_rows_but_other_sources_still_list() {
    let b = bench(".codex/config.toml", MARKED_CODEX);
    let uuid = "00000000-0000-4000-8000-0000000000d1";
    command_receipt(&b, uuid, "claude-code · remove · github", &["x"], None);
    // The same receipt, where a relative data dir would resolve it.
    let rel = PathBuf::from(format!("relative-data-{uuid}"));
    let commands = apply::command_receipts_dir(&rel);
    fs::create_dir_all(&commands).unwrap();
    let file = format!("{uuid}.json");
    fs::copy(apply::command_receipts_dir(&b.root.join("data")).join(&file), commands.join(&file)).unwrap();
    let places = SwitchPlaces { data_dir: rel.clone(), ..b.places.clone() };
    let found_codex = tokio::runtime::Runtime::new().unwrap().block_on(codex_beta_off(&b));
    let list = recent::list(&places, &b.skills);
    fs::remove_dir_all(&rel).unwrap();
    assert!(found_codex.exists());
    assert!(list.changes.iter().all(|c| c.source != ChangeSource::VendorCli), "{list:?}");
    assert_eq!(list.count, 1, "the codex switch still lists: {list:?}");
}

#[tokio::test]
async fn a_vendor_row_sits_among_the_others_by_time() {
    let b = bench(".codex/config.toml", MARKED_CODEX);
    let file = codex_beta_off(&b).await;
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    command_receipt_at(&b, "00000000-0000-4000-8000-0000000000e1", now, "claude-code · remove · github", &["x"], None);
    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    let key = format!("{}:alpha", file.display());
    ops::set_enabled_for(&b.places, &no_cli(), "codex", &key, false, |_| None).await.expect("alpha off");
    let names: Vec<_> = recent::list(&b.places, &b.skills).changes.into_iter().map(|c| c.name.unwrap()).collect();
    assert_eq!(names, ["alpha", "github", "beta"]);
}

#[test]
fn a_two_part_command_receipt_has_no_name() {
    let b = bench(".codex/config.toml", MARKED_CODEX);
    command_receipt(&b, "00000000-0000-4000-8000-0000000000e2", "gh skill · install", &["x"], None);
    let c = recent::list(&b.places, &b.skills).changes.remove(0);
    assert_eq!((c.source, c.name), (ChangeSource::VendorCli, None));
}

#[test]
fn undo_refuses_a_command_receipt_id_and_touches_nothing() {
    let b = bench(".codex/config.toml", MARKED_CODEX);
    let uuid = "00000000-0000-4000-8000-0000000000e3";
    command_receipt(&b, uuid, "claude-code · remove · github", &["x"], None);
    let dir = apply::command_receipts_dir(&b.root.join("data"));
    let before = fs::read(dir.join(format!("{uuid}.json"))).unwrap();
    let config = fs::read(b.file(".codex/config.toml")).unwrap();
    assert_eq!(recent::undo(&b.places, &b.skills, &format!("cmd:{uuid}")).unwrap_err(), SwitchFailure::NotUndoable);
    assert_eq!(recent::restore(&b.places, &b.skills, &format!("cmd:{uuid}")).unwrap_err(), SwitchFailure::NotUndoable);
    assert_eq!(fs::read(dir.join(format!("{uuid}.json"))).unwrap(), before);
    assert_eq!(fs::read(b.file(".codex/config.toml")).unwrap(), config);
    assert!(!b.places.backups.exists(), "no backup was made");
}
