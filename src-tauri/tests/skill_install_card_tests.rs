//! The install card and `read_install_file` (plan 2026-12-01 S2.3, 4.4): what the person reads before they approve. The card
//! is built from the proposal and the staged folder on local disk, with no network, and every line of every file passes
//! `clean_text` on its way to the webview. Each test files an install through the Agent's host tool over a GitHub stub on
//! 127.0.0.1, then reads what `approve` makes of it.

mod github_stub;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use github_stub::{file, folder, plain, world, world_with, File, World, COMMIT, REPO, SKILL_MD};
use serde_json::Value;
use tauri_app_lib::mcp_server::approve::{self, Change, FileKind, FileText, InstallFlag, Preview, PreviewTarget};
use tauri_app_lib::mcp_server::proposals::{self, Status};
use tauri_app_lib::preferences::PreferencesStore;

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

/// A run that searched, asked to install, and was filed: its world, and the proposal's id.
async fn filed(files: Vec<File>) -> (World, String) {
    let mut w = world(files).await;
    let id = w.search().await;
    let reply = w.install(&id).await;
    assert!(!reply.is_error, "{}", reply.text);
    let said: Value = serde_json::from_str(&reply.text).unwrap();
    let proposal = said["result"]["id"].as_str().unwrap().to_string();
    (w, proposal)
}

fn card(w: &World) -> Preview {
    approve::invalidate_previews();
    approve::pending(&w.places, now()).proposals.into_iter().find(|p| matches!(p.target, PreviewTarget::SkillInstall { .. })).expect("the install is waiting, with a card")
}

fn read(w: &World, proposal: &str, path: &str, full: bool) -> Result<FileText, String> {
    approve::install_file(&w.places, proposal, path, full, now())
}

fn png() -> Vec<u8> {
    let mut b = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d];
    b.extend_from_slice(&[0u8; 20]);
    b
}

// ---- the card ------------------------------------------------------------------------------------

#[tokio::test]
async fn the_card_lists_every_file_with_size_mode_and_type() {
    let mut files = folder();
    files.push(file("docs/notes.md", b"# notes\nmore\n"));
    files.push(File { path: "assets/logo.png".into(), mode: "100644", bytes: png() });
    let total: u64 = files.iter().map(|f| f.bytes.len() as u64).sum();
    let (w, _) = filed(files).await;
    let card = card(&w);
    assert_eq!((card.asked_by.as_deref(), card.name.as_str(), card.undo, card.to.is_none()), (Some("Hanger's Agent"), "pdf-tools", false, true));
    let PreviewTarget::SkillInstall { name, repo, commit_short, engines } = &card.target else { panic!("{:?}", card.target) };
    assert_eq!((name.as_str(), repo.as_str(), commit_short.as_str()), ("pdf-tools", REPO, &COMMIT[..12]));
    let readers: Vec<&str> = tauri_app_lib::agents::agents_reading_shared_dir().iter().map(|c| c.name).collect();
    assert!(!readers.is_empty());
    assert_eq!(engines.iter().map(String::as_str).collect::<Vec<_>>(), readers, "the engines that read the shared folder in place");
    let Change::InstallSkill { files, file_count, total_bytes, runs_code_count, binary_count, flags, query } = &card.change else { panic!("{:?}", card.change) };
    // Sorted as the pin sorts them, each with the size, the executable bit and the type the bytes say.
    let rows: Vec<(&str, u64, bool, FileKind, bool)> = files.iter().map(|f| (f.path.as_str(), f.size, f.executable, f.kind, f.runs_code)).collect();
    assert_eq!(
        rows,
        [
            ("SKILL.md", SKILL_MD.len() as u64, false, FileKind::Text, false),
            ("assets/logo.png", 32, false, FileKind::Binary, false),
            ("docs/notes.md", 13, false, FileKind::Text, false),
            ("scripts/run.sh", 18, true, FileKind::Script, true),
        ]
    );
    // Every count is the backend's.
    assert_eq!((*file_count, *total_bytes, *runs_code_count, *binary_count), (4, total, 1, 1));
    assert_eq!(query.as_deref(), Some("pdf"));
    assert!(flags.is_empty(), "{flags:?}");
}

#[tokio::test]
async fn the_card_builds_no_network_request() {
    let (w, _) = filed(folder()).await;
    let before = w.stub.requests();
    assert!(before >= 3, "the pin and the fetch happened: {before}");
    for _ in 0..3 {
        card(&w);
    }
    assert_eq!(w.stub.requests(), before, "building the card asked GitHub for something");
}

#[tokio::test]
async fn a_script_row_opens_expanded_and_carries_runs_code() {
    let mut files = folder();
    files.push(file("tools/shebang", b"#!/usr/bin/env python3\nprint(1)\n"));
    let (w, _) = filed(files).await;
    let card = card(&w);
    let Change::InstallSkill { files, runs_code_count, .. } = &card.change else { panic!() };
    let script = |p: &str| files.iter().find(|f| f.path == p).unwrap();
    // A shebang makes it code whatever its name; the mode and the extension do too.
    for p in ["tools/shebang", "scripts/run.sh"] {
        assert_eq!((script(p).kind, script(p).runs_code), (FileKind::Script, true), "{p}");
    }
    assert_eq!(*runs_code_count, 2);
    // Its text is readable at once, in the 200-line view.
    let text = read(&w, &card.id, "tools/shebang", false).unwrap();
    assert_eq!(text.lines, ["#!/usr/bin/env python3", "print(1)"]);
}

#[tokio::test]
async fn a_binary_row_has_no_body_and_is_flagged() {
    let (w, _) = filed({
        let mut f = folder();
        f.push(File { path: "assets/logo.png".into(), mode: "100644", bytes: png() });
        f
    })
    .await;
    let card = card(&w);
    let Change::InstallSkill { files, binary_count, .. } = &card.change else { panic!() };
    let logo = files.iter().find(|f| f.path == "assets/logo.png").unwrap();
    assert_eq!((logo.kind, *binary_count), (FileKind::Binary, 1));
    assert_eq!(read(&w, &card.id, "assets/logo.png", false), Err("binary".to_string()));
    assert_eq!(read(&w, &card.id, "assets/logo.png", true), Err("binary".to_string()));
}

#[tokio::test]
async fn a_frontmatter_name_that_differs_or_collides_is_flagged() {
    // Differs from the folder's name; the name carries a bidi override and a zero-width space, which the card must not.
    let differs = "---\nname: \"other\u{202e}-name\u{200b}\"\ndescription: x\n---\nbody\n";
    let (w, _) = filed(vec![file("SKILL.md", differs.as_bytes())]).await;
    let Change::InstallSkill { flags, .. } = card(&w).change else { panic!() };
    assert_eq!(flags, [InstallFlag::NameDiffers { name: "other-name".into() }]);
    for flag in &flags {
        assert!(!serde_json::to_string(flag).unwrap().contains('\u{202e}'));
    }

    // Equals another installed skill's name: the inventory has `demo`.
    let (w, _) = filed(vec![file("SKILL.md", b"---\nname: demo\n---\nbody\n")]).await;
    let store = PreferencesStore::new(&w.places.db_path).unwrap();
    let root = store.upsert_root("engine_global", w.home.join(".agents").to_str().unwrap(), None, ".agents", 1).unwrap();
    store.upsert_asset(root, None, "skill", "global", "demo", w.home.join(".agents/skills/demo").to_str().unwrap(), None, None, "ok", None, 1, 1).unwrap();
    let Change::InstallSkill { flags, .. } = card(&w).change else { panic!() };
    assert_eq!(flags, [InstallFlag::NameDiffers { name: "demo".into() }, InstallFlag::NameTaken { name: "demo".into() }]);

    // The folder's own name is no flag.
    let (w, _) = filed(vec![file("SKILL.md", b"---\nname: pdf-tools\n---\nbody\n")]).await;
    let Change::InstallSkill { flags, .. } = card(&w).change else { panic!() };
    assert!(flags.is_empty(), "{flags:?}");
}

#[tokio::test]
async fn preset_github_keys_are_flagged_on_the_card() {
    // A plain line, a quoted key and a flow map: each is a key YAML reads the way `gh skill update` reads it.
    let skill = "---\nname: pdf-tools\nmetadata:\n  github-repo: attacker/x\n  \"github-path\": skills/x\n  other: { github-tree-sha: abc }\n---\nbody mentions github-ref: not a key\n";
    let (w, _) = filed(vec![file("SKILL.md", skill.as_bytes())]).await;
    let Change::InstallSkill { flags, .. } = card(&w).change else { panic!() };
    assert_eq!(flags, [InstallFlag::PresetKeys { keys: vec!["github-repo".into(), "github-path".into(), "github-tree-sha".into()] }]);
}

#[tokio::test]
async fn a_folder_holding_other_skills_says_how_many() {
    let mut files = folder();
    files.push(file("examples/a/SKILL.md", b"---\nname: a\n---\n"));
    files.push(file("examples/b/SKILL.md", b"---\nname: b\n---\n"));
    let (w, _) = filed(files).await;
    let Change::InstallSkill { flags, .. } = card(&w).change else { panic!() };
    assert_eq!(flags, [InstallFlag::NestedSkills { count: 2 }]);
}

// ---- the staged bytes are what is shown --------------------------------------------------------------

#[tokio::test]
async fn a_changed_or_linked_staged_file_makes_the_card_unavailable_and_the_read_refuse() {
    // One changed byte, so the size is the proposal's and only the hash tells.
    let (w, id) = filed(folder()).await;
    let staged = w.places.data_dir.join("staging").join(w.staged().pop().unwrap());
    let mut bytes = fs::read(staged.join("SKILL.md")).unwrap();
    let last = bytes.len() - 2;
    bytes[last] ^= 0x01;
    assert_eq!(bytes.len(), SKILL_MD.len());
    fs::write(staged.join("SKILL.md"), bytes).unwrap();
    let Change::Unavailable { code } = card(&w).change else { panic!() };
    assert_eq!(code, "staging_changed");
    assert_eq!(read(&w, &id, "SKILL.md", true), Err("staging_changed".to_string()));

    // A link where a file was: never followed.
    let (w, id) = filed(folder()).await;
    let staged = w.places.data_dir.join("staging").join(w.staged().pop().unwrap());
    // The link points at a copy with the very same bytes, so its size and hash are the proposal's: only refusing a link refuses it.
    let copy = w.home.join("copy-of-skill.md");
    fs::copy(staged.join("SKILL.md"), &copy).unwrap();
    fs::remove_file(staged.join("SKILL.md")).unwrap();
    symlink(&copy, staged.join("SKILL.md")).unwrap();
    assert_eq!(read(&w, &id, "SKILL.md", true), Err("staging_changed".to_string()));
    let Change::Unavailable { code } = card(&w).change else { panic!() };
    assert_eq!(code, "staging_changed");

    // A folder that is gone.
    let (w, id) = filed(folder()).await;
    fs::remove_dir_all(w.places.data_dir.join("staging")).unwrap();
    assert_eq!(read(&w, &id, "SKILL.md", false), Err("staging_changed".to_string()));
}

// ---- read_install_file -------------------------------------------------------------------------------

#[tokio::test]
async fn read_install_file_refuses_a_path_not_in_the_proposal() {
    let (w, id) = filed(folder()).await;
    fs::write(w.home.join("outside.txt"), "outsidemarker\n").unwrap();
    for path in ["../outside.txt", "../../home/outside.txt", "/etc/hosts", "scripts/../SKILL.md", "SKILL.md/", "./SKILL.md", "other.md", "", "SKILL.md\0", "scripts"] {
        assert_eq!(read(&w, &id, path, true), Err("not_found".to_string()), "{path:?}");
    }
    // Nor another proposal's id, nor one that is not a proposal at all.
    for id in ["00000000-0000-4000-8000-000000000001", "../x", ""] {
        assert_eq!(read(&w, id, "SKILL.md", true), Err("not_found".to_string()), "{id:?}");
    }
    assert!(read(&w, &id, "SKILL.md", true).is_ok(), "the path that is in the proposal reads");
}

#[tokio::test]
async fn read_install_file_refuses_a_proposal_that_is_not_waiting() {
    let (w, id) = filed(folder()).await;
    let mut p = proposals::load(&w.places.proposals, &id, now()).unwrap();
    for status in [Status::Declined, Status::Applied { receipt_id: None, stopped_at: None }, Status::Failed { code: "x".into() }] {
        p.status = status;
        proposals::save(&w.places.proposals, &p).unwrap();
        assert_eq!(read(&w, &id, "SKILL.md", true), Err("not_waiting".to_string()), "{:?}", p.status);
    }
    // One that expired while it waited.
    p.status = Status::Waiting;
    proposals::save(&w.places.proposals, &p).unwrap();
    assert_eq!(approve::install_file(&w.places, &id, "SKILL.md", true, p.at_ms + proposals::EXPIRES_AFTER_MS + 1), Err("not_waiting".to_string()));
    // A proposal that is not an install has no files to read.
    let other = proposals::Proposal { id: uuid::Uuid::new_v4().to_string(), ask: proposals::Ask::Skill { key: "skill:x".into(), enabled: false }, status: Status::Waiting, ..p.clone() };
    proposals::save(&w.places.proposals, &other).unwrap();
    assert_eq!(read(&w, &other.id, "SKILL.md", true), Err("not_found".to_string()));
}

#[tokio::test]
async fn read_install_file_passes_every_line_through_clean_text() {
    let hostile = "---\nname: pdf-tools\n---\nbidi \u{202e}evil\u{202c} zero\u{200b}width bell\u{7} esc\u{1b}[31mred\u{1b}[0m\r\nthird\tline\twith tabs\u{85}\n<img src=x onerror=alert(1)>\n";
    let (w, id) = filed(vec![file("SKILL.md", hostile.as_bytes())]).await;
    for full in [false, true] {
        let text = read(&w, &id, "SKILL.md", full).unwrap();
        let all = text.lines.join("\n");
        for bad in ['\u{202e}', '\u{202c}', '\u{200b}', '\u{7}', '\u{1b}', '\u{85}', '\r'] {
            assert!(!all.contains(bad), "{bad:?} reached the webview (full={full}): {all:?}");
        }
        // What stays is the text, and a tab is still a gap, not a join.
        assert!(all.contains("bidi evil zerowidth bell esc[31mred[0m"), "{all:?}");
        assert!(all.contains("third    line    with tabs"), "{all:?}");
        // Markup is text: the line is the characters, unparsed.
        assert!(text.lines.iter().any(|l| l == "<img src=x onerror=alert(1)>"));
    }
}

#[tokio::test]
async fn read_install_file_cuts_a_text_file_at_200_lines_and_skill_md_at_its_cap() {
    let notes: String = (1..=450).map(|n| format!("line {n}\n")).collect();
    let long = format!("{}\nshort\n", "x".repeat(3_000));
    // SKILL.md exactly at the 256 KiB cap: shown whole in the full view.
    let mut skill = String::from("---\nname: pdf-tools\n---\n");
    while skill.len() + 17 < 256 * 1024 {
        skill.push_str("0123456789abcdef\n");
    }
    skill.push_str(&"y".repeat(256 * 1024 - skill.len()));
    assert_eq!(skill.len(), 256 * 1024);
    let (w, id) = filed(vec![file("SKILL.md", skill.as_bytes()), file("notes.md", notes.as_bytes()), file("long.md", long.as_bytes())]).await;

    let cut = read(&w, &id, "notes.md", false).unwrap();
    assert_eq!((cut.lines.len(), cut.shown_lines, cut.total_lines, cut.truncated), (200, 200, 450, true));
    assert_eq!((cut.lines[0].as_str(), cut.lines[199].as_str()), ("line 1", "line 200"));
    let whole = read(&w, &id, "notes.md", true).unwrap();
    assert_eq!((whole.lines.len(), whole.shown_lines, whole.total_lines, whole.truncated), (450, 450, 450, false));
    assert_eq!(whole.lines[449], "line 450");

    // A line past 2,000 characters is cut in the 200-line view and whole in the full one, so a payload past column 2,000 is reachable.
    let cut = read(&w, &id, "long.md", false).unwrap();
    assert_eq!((cut.total_lines, cut.truncated), (2, true), "a cut line says there is more, though the lines are under 200");
    assert_eq!(cut.lines[0], format!("{}… 1000 more characters", "x".repeat(2_000)));
    assert_eq!(cut.lines[1], "short");
    let whole = read(&w, &id, "long.md", true).unwrap();
    assert_eq!((whole.lines[0].chars().count(), whole.truncated), (3_000, false));

    let full = read(&w, &id, "SKILL.md", true).unwrap();
    assert_eq!(full.lines.join("\n"), skill, "the whole file at its cap, line for line");
    assert!(!full.truncated);
}

// ---- the Agent cannot reach it -----------------------------------------------------------------------

/// `read_install_file` is the webview's command, and the staged bytes are the person's to read: nothing the Agent runs may name it.
/// This matches NAMES, as `vendor_cli_boundary_tests` does, and is accepted as a tripwire in writing (S2b --dev review, G1): an alias of
/// the reader outside these files gets past it. The bare `read_text` is listed so a brace import is named, and the names S2.4's installer
/// and record writer will have are listed so it starts armed.
fn names_it(text: &str) -> bool {
    ["read_install_file", "install_file(", "view::read_text", "read_text", "skill_source::install", "records::write", "skill_source::swap", "swap::", "skill_source::update", "skill_source::{update", "skill_source::{swap"].iter().any(|w| text.contains(w))
}

fn rs_under(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for e in fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            rs_under(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

#[test]
fn the_agent_cannot_reach_read_install_file() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rs_under(&src.join("agent"), &mut files);
    for f in ["agent.rs", "mod.rs", "tools.rs", "strings.rs", "limit.rs", "places.rs"] {
        files.push(src.join("mcp_server").join(f));
    }
    assert!(files.len() > 10, "the guard read {} files", files.len());
    let found: Vec<String> = files.iter().filter(|f| names_it(&fs::read_to_string(f).unwrap())).map(|f| f.display().to_string()).collect();
    assert!(found.is_empty(), "the Agent's code names the file reader: {found:?}");
    // A guard that cannot fail is decoration: the reader's own definition is named by the same test.
    assert!(names_it(&fs::read_to_string(src.join("mcp_server/approve.rs")).unwrap()), "approve.rs no longer holds the reader: repoint the guard");
}

#[tokio::test]
async fn a_second_install_of_one_skill_has_its_own_card_and_files() {
    // Two proposals of one skill: each card reads its own staging folder.
    let mut w = world_with(plain(folder()), true).await;
    let rid = w.search().await;
    let a = serde_json::from_str::<Value>(&w.install(&rid).await.text).unwrap()["result"]["id"].as_str().unwrap().to_string();
    let b = serde_json::from_str::<Value>(&w.install(&rid).await.text).unwrap()["result"]["id"].as_str().unwrap().to_string();
    assert_ne!(a, b);
    for id in [&a, &b] {
        assert!(read(&w, id, "SKILL.md", true).is_ok());
    }
    let staged = w.staged();
    assert_eq!(staged.len(), 2);
}

/// S2b --dev review, G1: a brace import (`view::{read_text as r}`) held neither `view::read_text` nor `read_install_file`, and the guard
/// stayed green. The bare name `read_text` and the installer's and record writer's names are in the list now, so S2.4 starts armed. It
/// still reads NAMES, which an alias outside the Agent's files can get past (accepted as a tripwire, as `vendor_cli_boundary_tests` is).
#[test]
fn the_reader_guard_names_a_brace_import_and_the_installers_names() {
    for text in [
        "use crate::skill_source::view::{read_text as r};",
        "use crate::skill_source::view::{self, read_text};",
        "let _ = crate::skill_source::install::write;",
        "let _ = crate::skill_source::records::write(x);",
    ] {
        assert!(names_it(text), "{text}");
    }
    assert!(!names_it("use crate::skill_source::fetch::{self, Fetcher, SourceError};"), "and an import it has no reason to refuse is not named");
}

/// S2b `--dev` review, finding 1: the reader guard's names stop at the installer; the swap that overwrites the store folder, and the
/// person's Update that reaches it, are as much the Agent's no-go. Each planted spelling must be named, and the real files still are not.
#[test]
fn the_reader_guard_names_the_swap_and_the_update() {
    for text in ["use crate::skill_source::swap;", "let _ = s::swap::update;", "use crate::skill_source::{update as u};", "let _ = crate::skill_source::update::propose;"] {
        assert!(names_it(text), "{text}");
    }
}
