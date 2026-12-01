//! The Rust half of src-tauri/tests/fixtures/paste_cases.json, which `src/utils/pasteServer.test.ts` reads
//! for the parser: what the judge does with each server the parser is expected to make. `check` is
//! `entry::check`'s first refusal; `engines` is `plan_add`'s answer at the machine scope for the four add
//! engines. A server the TypeScript reader makes that the Rust judge would answer differently is a row that
//! fails here. `notes` is `ops::verdict_note`'s answer for each engine, and absent means none.

use serde_json::Value;
use tauri_app_lib::mcp::registry::ENTRY_WRITES;
use tauri_app_lib::mcp::findings::container_env_literal;
use tauri_app_lib::mcp::switch::entry::{check, refuse_launch, EntryError, Literals, NewServer};
use tauri_app_lib::mcp::switch::ops::{self, SwitchFailure};

const ENGINES: [&str; 4] = ["claude-code", "codex", "gemini", "antigravity"];

/// The placeholder stands for a credential-shaped string, so no such text sits in the file.
fn cases() -> Vec<Value> {
    let text = include_str!("fixtures/paste_cases.json").replace("<GHP24>", &format!("ghp_{}", "a".repeat(24)));
    let file: Value = serde_json::from_str(&text).expect("paste_cases.json is JSON");
    file["cases"].as_array().expect("cases").clone()
}

fn code_of(result: Option<SwitchFailure>) -> String {
    result.map_or("ok".to_string(), |failure| failure.code().to_string())
}

#[test]
fn the_judge_answers_each_server_the_parser_is_expected_to_make() {
    let rows = cases();
    let mut seen = 0;
    for row in &rows {
        let Some(expect) = row.get("expect") else { continue };
        let id = row["id"].as_str().unwrap();
        // The serde shape itself is checked here: EnvRef and HeaderRef refuse an unknown field.
        let server: NewServer = serde_json::from_value(expect["server"].clone()).unwrap_or_else(|e| panic!("row {id}: {e}"));
        let want = &row["rust"];
        let checked = check(&server).err().map(SwitchFailure::from);
        assert_eq!(code_of(checked), want["check"].as_str().unwrap(), "row {id}: check");
        let engines = want["engines"].as_array().unwrap_or_else(|| panic!("row {id} has no engines"));
        assert_eq!(engines.len(), ENGINES.len(), "row {id}");
        for (engine, want) in ENGINES.iter().zip(engines) {
            let got = ops::plan_add(ENTRY_WRITES, engine, None, &server, &Literals::default()).err();
            assert_eq!(code_of(got), want.as_str().unwrap(), "row {id}: {engine}");
        }
        // A reference in the command or an argument the engine replaces itself (A4 disagreement 3): null where
        // the row has no `notes`, so a row that gained one by accident fails here.
        let notes = want.get("notes").and_then(Value::as_array).cloned().unwrap_or_else(|| vec![Value::Null; ENGINES.len()]);
        assert_eq!(notes.len(), ENGINES.len(), "row {id}: notes");
        for ((engine, want), take) in ENGINES.iter().zip(&notes).zip(engines) {
            // `check_for_add` notes only a row it would take, which is what `engines` says here.
            let got = (take == "ok").then(|| ops::verdict_note(engine, &server)).flatten().map(|note| serde_json::to_value(note).unwrap());
            assert_eq!(got.unwrap_or(Value::Null), *want, "row {id}: {engine} note");
        }
        seen += 1;
    }
    assert!(seen >= 75, "only {seen} rows carry a server: the table must not be emptied");
    assert!(rows.len() >= 119, "only {} rows: the table must not be emptied", rows.len());
    // sub1 and sub2 are the only fixture cover of what Claude Code and Gemini replace (A4 disagreement 3).
    let noted = rows.iter().filter(|row| row["rust"]["notes"].as_array().is_some_and(|n| n.iter().any(|v| !v.is_null()))).count();
    assert!(noted >= 2, "only {noted} rows carry a note");
}

#[test]
fn a_row_names_its_refusal_or_its_reading_and_nothing_else() {
    for row in cases() {
        let id = row["id"].as_str().unwrap().to_string();
        let has = |key: &str| row.get(key).is_some();
        assert!(has("refusal") != has("expect"), "row {id}: a refusal or a reading, not both and not neither");
        assert!(has("input") != has("gen"), "row {id}: an input or a generator");
    }
}

/// The judge's half of src-tauri/tests/fixtures/docker_env_cases.json, which the Vitest reads for the reader:
/// one table of docker layouts, so the rule is not held in two languages with nothing making them agree.
#[test]
fn the_judge_reads_every_env_flag_of_every_docker_layout() {
    let text = include_str!("fixtures/docker_env_cases.json");
    let file: Value = serde_json::from_str(text).expect("docker_env_cases.json is JSON");
    let rows = file["cases"].as_array().expect("cases");
    assert!(rows.len() >= 37, "the table must not be emptied");
    let (mut literal, mut passing) = (0, 0);
    for row in rows {
        let id = row["id"].as_str().unwrap();
        let command = row["command"].as_str().unwrap();
        let args: Vec<String> = row["args"].as_array().unwrap().iter().map(|a| a.as_str().unwrap().to_string()).collect();
        let want = row["literal"].as_bool().unwrap();
        assert_eq!(container_env_literal(command, &args), want, "layout {id}: the rule");
        let judged = refuse_launch(command, &args, None);
        if want {
            assert_eq!(judged, Err(EntryError::SecretInEntry), "layout {id}: the launch check");
            literal += 1;
        } else {
            assert_eq!(judged, Ok(()), "layout {id}: a pass-through is not refused");
            passing += 1;
        }
    }
    assert!(literal >= 24 && passing >= 13, "{literal} refused, {passing} passed");
}

/// The substitution table outside the fixture (A4 disagreement 3): Claude Code replaces `${NAME}` and not a bare
/// `$NAME`, Gemini both, and Codex and Antigravity are unmeasured, so neither is claimed.
#[test]
fn the_substitution_table_is_what_a4_measured() {
    use tauri_app_lib::mcp::registry::substitutes_in_launch;
    let got: Vec<(&str, bool, bool)> = ENGINES.iter().map(|e| (*e, substitutes_in_launch(e, false), substitutes_in_launch(e, true))).collect();
    assert_eq!(got, [("claude-code", true, false), ("codex", false, false), ("gemini", true, true), ("antigravity", false, false)]);
    assert!(!substitutes_in_launch("some-other-host", false) && !substitutes_in_launch("some-other-host", true));
}
