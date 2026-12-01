//! The Rust half of src-tauri/tests/fixtures/paste_cases.json, which `src/utils/pasteServer.test.ts` reads
//! for the parser: what the judge does with each server the parser is expected to make. `check` is
//! `entry::check`'s first refusal; `engines` is `plan_add`'s answer at the machine scope for the four add
//! engines. A server the TypeScript reader makes that the Rust judge would answer differently is a row that
//! fails here.

use serde_json::Value;
use tauri_app_lib::mcp::registry::ENTRY_WRITES;
use tauri_app_lib::mcp::switch::entry::{check, Literals, NewServer};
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
        seen += 1;
    }
    assert!(seen >= 60, "only {seen} rows carry a server: the table must not be emptied");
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
